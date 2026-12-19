use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

use crate::choices::Choices;
use crate::history;
use crate::torrents::store::{self, Torrent};

const MIGRATIONS: [&str; 5] = [
    include_str!("../migrations/0001_downloads.sql"),
    include_str!("../migrations/0002_torrents.sql"),
    include_str!("../migrations/0003_choices.sql"),
    include_str!("../migrations/0004_settings.sql"),
    include_str!("../migrations/0005_history.sql"),
];

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

/// Opens the database and applies the migrations it has not seen. one-dl is a
/// single process with its own SQLite file, so migrations run at start
/// (`PRAGMA user_version` counts the applied ones).
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let applied: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
        conn.execute_batch(&format!(
            "BEGIN; {sql} PRAGMA user_version = {}; COMMIT;",
            index + 1
        ))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Download {
    pub id: String,
    pub url: String,
    pub site: String,
    pub engine: String,
    pub status: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub received: i64,
    pub total: Option<i64>,
    pub files_done: i64,
    pub speed: i64,
    pub eta: Option<i64>,
    pub error_kind: Option<String>,
    pub error: Option<String>,
    /// Whether `log` has what the program wrote before it failed.
    pub has_log: bool,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    pub files: Vec<File>,
    pub torrent: Option<Torrent>,
    #[serde(skip)]
    pub choices: Choices,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct File {
    pub path: String,
    pub size: i64,
}

const COLUMNS: &str = "id, url, site, engine, status, title, kind, received, total, files_done, speed, eta, error_kind, error, created_at, finished_at, choices, log IS NOT NULL";

fn download(row: &Row) -> rusqlite::Result<Download> {
    Ok(Download {
        id: row.get(0)?,
        url: row.get(1)?,
        site: row.get(2)?,
        engine: row.get(3)?,
        status: row.get(4)?,
        title: row.get(5)?,
        kind: row.get(6)?,
        received: row.get(7)?,
        total: row.get(8)?,
        files_done: row.get(9)?,
        speed: row.get(10)?,
        eta: row.get(11)?,
        error_kind: row.get(12)?,
        error: row.get(13)?,
        has_log: row.get(17)?,
        created_at: row.get(14)?,
        finished_at: row.get(15)?,
        files: Vec::new(),
        torrent: None,
        choices: row.get::<_, Option<Choices>>(16)?.unwrap_or_default(),
    })
}

pub fn insert(
    conn: &Connection,
    id: &str,
    url: &str,
    site: &str,
    engine: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO downloads (id, url, site, engine, status, created_at) VALUES (?1, ?2, ?3, ?4, 'queued', ?5)",
        params![id, url, site, engine, now()],
    )?;
    Ok(())
}

/// Every download, oldest first, with its files. The list is bounded by what
/// one person queues; finished entries leave it when removed.
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Download>> {
    let mut items: Vec<Download> = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM downloads ORDER BY created_at, rowid"
        ))?
        .query_map([], download)?
        .collect::<rusqlite::Result<_>>()?;
    let mut files = conn.prepare("SELECT download_id, path, size FROM files ORDER BY path")?;
    let rows = files.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            File {
                path: row.get(1)?,
                size: row.get(2)?,
            },
        ))
    })?;
    for row in rows {
        let (id, file) = row?;
        if let Some(item) = items.iter_mut().find(|item| item.id == id) {
            item.files.push(file);
        }
    }
    store::attach(conn, &mut items)?;
    Ok(items)
}

pub fn get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Download>> {
    let item = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM downloads WHERE id = ?1"),
            [id],
            download,
        )
        .optional()?;
    let Some(mut item) = item else {
        return Ok(None);
    };
    item.files = conn
        .prepare("SELECT path, size FROM files WHERE download_id = ?1 ORDER BY path")?
        .query_map([id], |row| {
            Ok(File {
                path: row.get(0)?,
                size: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    store::attach(conn, std::slice::from_mut(&mut item))?;
    Ok(Some(item))
}

/// How many links download at once, or `None` when the user has not chosen.
pub fn parallel(conn: &Connection) -> rusqlite::Result<Option<u32>> {
    conn.query_row("SELECT parallel FROM settings", [], |row| row.get(0))
        .optional()
}

pub fn set_parallel(conn: &Connection, parallel: u32) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (id, parallel) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET parallel = excluded.parallel",
        [parallel],
    )?;
    Ok(())
}

/// What the Homepage dashboard shows. Its fields are a public contract
/// (`docs/homepage-widget.md`).
#[derive(Debug, Serialize, PartialEq)]
pub struct Summary {
    pub active: i64,
    pub queued: i64,
    pub failed: i64,
    /// Bytes per second, all running downloads together.
    pub speed: i64,
}

pub fn summary(conn: &Connection) -> rusqlite::Result<Summary> {
    conn.query_row(
        "SELECT count(*) FILTER (WHERE status = 'running'),
                count(*) FILTER (WHERE status = 'queued'),
                count(*) FILTER (WHERE status = 'failed'),
                coalesce(sum(speed) FILTER (WHERE status = 'running'), 0)
         FROM downloads",
        [],
        |row| {
            Ok(Summary {
                active: row.get(0)?,
                queued: row.get(1)?,
                failed: row.get(2)?,
                speed: row.get(3)?,
            })
        },
    )
}

/// The oldest queued web download, which starts next.
pub fn next_queued(conn: &Connection) -> rusqlite::Result<Option<Download>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM downloads WHERE status = 'queued' AND engine <> ?1 ORDER BY created_at, rowid LIMIT 1"),
        [store::ENGINE],
        download,
    )
    .optional()
}

/// Sets the status of a download, and clears what the old status left behind.
pub fn set_status(conn: &Connection, id: &str, status: &str) -> rusqlite::Result<bool> {
    let finished = (status == "done" || status == "failed").then(now);
    let changed = conn.execute(
        "UPDATE downloads SET status = ?2, speed = 0, eta = NULL, finished_at = ?3,
           error_kind = CASE WHEN ?2 = 'failed' THEN error_kind ELSE NULL END,
           error = CASE WHEN ?2 = 'failed' THEN error ELSE NULL END,
           log = CASE WHEN ?2 = 'failed' THEN log ELSE NULL END
         WHERE id = ?1",
        params![id, status, finished],
    )?;
    Ok(changed > 0)
}

pub fn set_engine(conn: &Connection, id: &str, engine: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE downloads SET engine = ?2 WHERE id = ?1",
        params![id, engine],
    )?;
    Ok(())
}

/// Keeps a download out of the history.
pub fn set_incognito(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE downloads SET incognito = 1 WHERE id = ?1", [id])?;
    Ok(())
}

/// What the program wrote before the download failed, if it wrote something.
pub fn log(conn: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT log FROM downloads WHERE id = ?1", [id], |row| {
        row.get(0)
    })
    .optional()
    .map(Option::flatten)
}

/// The name to show until the program says the real one.
pub fn set_title(conn: &Connection, id: &str, title: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE downloads SET title = ?2 WHERE id = ?1",
        params![id, title],
    )?;
    Ok(())
}

pub fn set_info(
    conn: &Connection,
    id: &str,
    title: Option<&str>,
    kind: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE downloads SET title = COALESCE(?2, title), kind = ?3 WHERE id = ?1",
        params![id, title, kind],
    )?;
    Ok(())
}

pub fn set_progress(
    conn: &Connection,
    id: &str,
    received: u64,
    total: Option<u64>,
    speed: u64,
    eta: Option<u64>,
) -> rusqlite::Result<()> {
    // A step saved just after a pause must not bring the speed back.
    conn.execute(
        "UPDATE downloads SET received = ?2, total = ?3,
           speed = CASE WHEN status = 'running' THEN ?4 ELSE 0 END,
           eta = CASE WHEN status = 'running' THEN ?5 END
         WHERE id = ?1",
        params![
            id,
            received as i64,
            total.map(|t| t as i64),
            speed as i64,
            eta.map(|e| e as i64)
        ],
    )?;
    Ok(())
}

pub fn set_files_done(conn: &Connection, id: &str, count: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE downloads SET files_done = ?2 WHERE id = ?1",
        params![id, count],
    )?;
    Ok(())
}

/// Marks a download failed. `log` is already without links and cookies.
pub fn fail(
    conn: &Connection,
    id: &str,
    kind: &str,
    message: &str,
    log: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE downloads SET status = 'failed', error_kind = ?2, error = ?3, speed = 0, eta = NULL, finished_at = ?4, log = ?5 WHERE id = ?1",
        params![id, kind, message, now(), log],
    )?;
    Ok(())
}

/// Marks a download done with the files it left and writes it in the history,
/// in one transaction.
pub fn finish(
    conn: &mut Connection,
    id: &str,
    files: &[File],
    title: Option<&str>,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for file in files {
        tx.execute(
            "INSERT OR REPLACE INTO files (download_id, path, size) VALUES (?1, ?2, ?3)",
            params![id, file.path, file.size],
        )?;
    }
    let total: i64 = files.iter().map(|f| f.size).sum();
    tx.execute(
        "UPDATE downloads SET status = 'done', title = COALESCE(title, ?2), received = ?3, total = ?3,
           files_done = ?4, speed = 0, eta = NULL, error_kind = NULL, error = NULL, log = NULL, finished_at = ?5 WHERE id = ?1",
        params![id, title, total, files.len() as i64, now()],
    )?;
    history::record(&tx, id)?;
    tx.commit()
}

/// The names in the download folder that belong to a download in the list.
/// One whose files were moved away keeps its names: removing it deletes by
/// name, which must not reach the files of another download.
pub fn held_names(conn: &Connection) -> rusqlite::Result<HashSet<String>> {
    conn.prepare(
        "SELECT path FROM files
         UNION
         SELECT CASE t.folder WHEN '' THEN d.title ELSE t.folder END
         FROM torrents t JOIN downloads d ON d.id = t.download_id",
    )?
    .query_map([], |row| {
        let path: String = row.get(0)?;
        Ok(path.split('/').next().unwrap_or(&path).to_string())
    })?
    .collect()
}

pub fn delete(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM downloads WHERE id = ?1", [id])? > 0)
}

/// Downloads cut short by a restart go back in the queue.
pub fn requeue_interrupted(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE downloads SET status = 'queued', speed = 0, eta = NULL WHERE status = 'running'",
        [],
    )
}

/// Every stored `cookies.txt` line, or `None`. yt-dlp and gallery-dl send
/// each cookie only to its own domain, so a short link (`youtu.be`) gets the
/// cookies of the site it leads to (`youtube.com`).
pub fn all_cookies(conn: &Connection) -> rusqlite::Result<Option<String>> {
    let lines = conn
        .prepare("SELECT value FROM cookies ORDER BY domain")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .concat();
    Ok((!lines.is_empty()).then_some(lines))
}

/// The domains that have a cookie. Values never leave the server.
pub fn cookie_domains(conn: &Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    conn.prepare("SELECT domain, updated_at FROM cookies ORDER BY domain")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Replaces the cookies of each site in `sites` (site → its lines), in one
/// transaction: a browser's file names hundreds of sites.
pub fn set_cookies(
    conn: &mut Connection,
    sites: &std::collections::BTreeMap<String, String>,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    let at = now();
    for (domain, value) in sites {
        tx.execute(
            "INSERT INTO cookies (domain, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (domain) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![domain, value, at],
        )?;
    }
    tx.commit()
}

pub fn delete_all_cookies(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM cookies", [])
}

pub fn delete_cookie(conn: &Connection, domain: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM cookies WHERE domain = ?1", [domain])? > 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn migrate_for_tests(conn: &Connection) {
        migrate(conn).expect("migrate");
    }

    fn memory() -> Connection {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .expect("pragma");
        migrate(&conn).expect("migrate");
        conn
    }

    #[test]
    fn migrations_run_once() {
        let conn = memory();
        migrate(&conn).expect("second run is a no-op");
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .expect("version");
        assert_eq!(version, MIGRATIONS.len() as i64);
    }

    #[test]
    fn a_link_from_before_the_choices_gets_the_usual_ones() {
        let conn = Connection::open_in_memory().expect("memory db");
        for sql in &MIGRATIONS[..2] {
            conn.execute_batch(sql).expect("old schema");
        }
        conn.execute_batch("PRAGMA user_version = 2;")
            .expect("version");
        insert(&conn, "old", "https://a", "a", "yt-dlp").expect("insert");
        migrate(&conn).expect("migrate");
        let item = next_queued(&conn).expect("next").expect("item");
        assert_eq!(item.choices, Choices::default());
    }

    #[test]
    fn queue_runs_oldest_first_and_restart_requeues() {
        let conn = memory();
        insert(&conn, "a", "https://a", "a", "yt-dlp").expect("insert");
        insert(&conn, "b", "https://b", "b", "yt-dlp").expect("insert");
        assert_eq!(
            next_queued(&conn).expect("next").map(|d| d.id),
            Some("a".into())
        );
        set_status(&conn, "a", "running").expect("status");
        assert_eq!(
            next_queued(&conn).expect("next").map(|d| d.id),
            Some("b".into())
        );
        assert_eq!(requeue_interrupted(&conn).expect("requeue"), 1);
        assert_eq!(
            get(&conn, "a").expect("get").map(|d| d.status),
            Some("queued".into())
        );
    }

    #[test]
    fn the_summary_counts_each_state_and_adds_the_speeds() {
        let conn = memory();
        let counts = |active, queued, failed, speed| Summary {
            active,
            queued,
            failed,
            speed,
        };
        assert_eq!(summary(&conn).expect("empty"), counts(0, 0, 0, 0));
        for id in ["a", "b", "c", "d", "e", "f"] {
            insert(&conn, id, "https://x", "x", "yt-dlp").expect("insert");
        }
        for (id, speed) in [("a", 100), ("b", 20), ("c", 7)] {
            set_status(&conn, id, "running").expect("run");
            set_progress(&conn, id, 1, None, speed, None).expect("progress");
        }
        set_status(&conn, "c", "paused").expect("pause");
        set_progress(&conn, "c", 2, None, 7, Some(9)).expect("late progress");
        let paused = get(&conn, "c").expect("get").expect("row");
        assert_eq!((paused.received, paused.speed, paused.eta), (2, 0, None));
        fail(&conn, "d", "other", "No", None).expect("fail");
        set_status(&conn, "e", "done").expect("done");
        assert_eq!(summary(&conn).expect("summary"), counts(2, 1, 1, 120));
    }

    #[test]
    fn a_retry_clears_the_error() {
        let conn = memory();
        insert(&conn, "a", "https://a", "a", "yt-dlp").expect("insert");
        fail(&conn, "a", "login", "Sign in", Some("ERROR: x")).expect("fail");
        let failed = get(&conn, "a").expect("get").expect("row");
        assert_eq!(
            (failed.error_kind.as_deref(), failed.finished_at.is_some()),
            (Some("login"), true)
        );
        set_status(&conn, "a", "queued").expect("requeue");
        let queued = get(&conn, "a").expect("get").expect("row");
        assert_eq!(
            (queued.error_kind, queued.error, queued.finished_at),
            (None, None, None)
        );
    }

    #[test]
    fn finish_stores_files_and_delete_removes_them() {
        let mut conn = memory();
        insert(&conn, "a", "https://a", "a", "gallery-dl").expect("insert");
        let files = vec![
            File {
                path: "g/1.jpg".into(),
                size: 10,
            },
            File {
                path: "g/2.jpg".into(),
                size: 5,
            },
        ];
        finish(&mut conn, "a", &files, Some("Gallery")).expect("finish");
        let done = &list(&conn).expect("list")[0];
        assert_eq!(
            (
                done.status.as_str(),
                done.total,
                done.files_done,
                done.files.len()
            ),
            ("done", Some(15), 2, 2)
        );
        assert!(delete(&conn, "a").expect("delete"));
        let left: i64 = conn
            .query_row("SELECT count(*) FROM files", [], |r| r.get(0))
            .expect("count");
        assert_eq!(left, 0);
    }

    fn sites(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(site, lines)| (site.to_string(), lines.to_string()))
            .collect()
    }

    #[test]
    fn an_import_replaces_the_sites_it_names_and_keeps_the_others() {
        let mut conn = memory();
        assert_eq!(all_cookies(&conn).expect("none"), None);
        set_cookies(
            &mut conn,
            &sites(&[("reddit.com", "a\n"), ("youtube.com", "b\n")]),
        )
        .expect("set");
        set_cookies(&mut conn, &sites(&[("reddit.com", "c\n")])).expect("replace");
        assert_eq!(all_cookies(&conn).expect("all").as_deref(), Some("c\nb\n"));
        assert_eq!(cookie_domains(&conn).expect("domains").len(), 2);
        assert!(delete_cookie(&conn, "reddit.com").expect("delete"));
        assert!(!delete_cookie(&conn, "reddit.com").expect("delete again"));
        assert_eq!(delete_all_cookies(&conn).expect("delete all"), 1);
        assert_eq!(all_cookies(&conn).expect("none left"), None);
    }
}
