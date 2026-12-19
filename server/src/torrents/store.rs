//! The torrent tables. A torrent is a row of `downloads` with the engine
//! `torrent`, plus the row here with what only torrents have.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::metainfo::Metainfo;
use crate::db::{self, Download};

pub const ENGINE: &str = "torrent";

/// What ends the seeding of one torrent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Limit {
    /// The ratio and the days of the settings, whichever comes first.
    Settings,
    None,
    /// The ratio of this torrent, and no time limit.
    Own,
}

impl Limit {
    fn as_str(self) -> &'static str {
        match self {
            Limit::Settings => "settings",
            Limit::None => "none",
            Limit::Own => "own",
        }
    }

    fn parse(text: &str) -> Self {
        match text {
            "none" => Limit::None,
            "own" => Limit::Own,
            _ => Limit::Settings,
        }
    }
}

/// Why a finished torrent no longer seeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stopped {
    Ratio,
    Time,
    User,
    Vpn,
    /// Its files were moved or deleted.
    Files,
    Error,
}

impl Stopped {
    pub fn as_str(self) -> &'static str {
        match self {
            Stopped::Ratio => "ratio",
            Stopped::Time => "time",
            Stopped::User => "user",
            Stopped::Vpn => "vpn",
            Stopped::Files => "files",
            Stopped::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// A torrent starts without a VPN only after the owner confirms.
    pub ask_without_vpn: bool,
    /// `None` is no limit, here and below.
    pub ratio: Option<f64>,
    pub days: Option<i64>,
    /// Bytes per second.
    pub download_limit: Option<u32>,
    pub upload_limit: Option<u32>,
}

/// The lowest speed limit. The library asks its limiter for blocks of 16 KiB
/// and fails when the limit of one second is smaller than a block.
const LOWEST_SPEED: u32 = 100_000;
const HIGHEST_RATIO: f64 = 1000.0;
const HIGHEST_DAYS: i64 = 3650;

pub fn is_ratio(ratio: f64) -> bool {
    ratio > 0.0 && ratio <= HIGHEST_RATIO
}

impl Settings {
    pub fn is_valid(&self) -> bool {
        let speed = |limit: Option<u32>| limit.is_none_or(|limit| limit >= LOWEST_SPEED);
        self.ratio.is_none_or(is_ratio)
            && self
                .days
                .is_none_or(|days| (1..=HIGHEST_DAYS).contains(&days))
            && speed(self.download_limit)
            && speed(self.upload_limit)
    }
}

/// What the interface shows of a torrent besides its download.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Torrent {
    /// What the library is doing with it now.
    pub activity: Activity,
    pub peers: usize,
    /// Bytes per second.
    pub upload_speed: u64,
    pub uploaded: i64,
    /// Uploaded bytes divided by the size of the chosen files.
    pub ratio: f64,
    pub seeding_seconds: i64,
    pub limit: Limit,
    /// The limits that apply to this torrent, from `limit` and the settings.
    pub ratio_limit: Option<f64>,
    pub seconds_limit: Option<i64>,
    pub stopped: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    /// Not in use: waiting in the queue, paused, failed or no longer seeding.
    #[default]
    Idle,
    /// Reading the files already on disk, after a start.
    Checking,
    /// Exchanging data, or looking for someone to do it with.
    Active,
    /// The VPN it must use is not up.
    WaitingForVpn,
}

/// A torrent the library should have open.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub id: String,
    pub hash: String,
    pub folder: String,
    pub selected: Vec<usize>,
    pub without_vpn: bool,
    /// Finished, so it only uploads.
    pub seeding: bool,
    pub size: i64,
    pub uploaded: i64,
    pub seeding_seconds: i64,
    pub ratio_limit: Option<f64>,
    pub seconds_limit: Option<i64>,
}

const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

fn limits(limit: Limit, own: Option<f64>, settings: &Settings) -> (Option<f64>, Option<i64>) {
    match limit {
        Limit::Settings => (settings.ratio, settings.days.map(|d| d * SECONDS_PER_DAY)),
        Limit::None => (None, None),
        Limit::Own => (own, None),
    }
}

pub fn ratio(uploaded: i64, size: i64) -> f64 {
    uploaded as f64 / size.max(1) as f64
}

pub fn settings(conn: &Connection) -> rusqlite::Result<Settings> {
    conn.query_row(
        "SELECT ask_without_vpn, ratio, days, download_limit, upload_limit FROM torrent_settings",
        [],
        |row| {
            Ok(Settings {
                ask_without_vpn: row.get(0)?,
                ratio: row.get(1)?,
                days: row.get(2)?,
                download_limit: row.get(3)?,
                upload_limit: row.get(4)?,
            })
        },
    )
}

pub fn set_settings(conn: &Connection, new: &Settings) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE torrent_settings SET ask_without_vpn = ?1, ratio = ?2, days = ?3, download_limit = ?4, upload_limit = ?5",
        params![
            new.ask_without_vpn,
            new.ratio,
            new.days,
            new.download_limit,
            new.upload_limit
        ],
    )?;
    Ok(())
}

pub fn exists(conn: &Connection, hash: &str) -> rusqlite::Result<bool> {
    conn.prepare("SELECT 1 FROM torrents WHERE info_hash = ?1")?
        .exists([hash])
}

pub struct New<'a> {
    pub id: &'a str,
    pub info: &'a Metainfo,
    pub bytes: &'a [u8],
    pub folder: &'a str,
    pub selected: &'a [usize],
    pub without_vpn: bool,
    pub incognito: bool,
}

pub fn insert(conn: &mut Connection, new: &New) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    db::insert(&tx, new.id, &new.info.magnet, "", ENGINE)?;
    db::set_info(&tx, new.id, Some(&new.info.name), ENGINE)?;
    if new.incognito {
        db::set_incognito(&tx, new.id)?;
    }
    let size: u64 = new
        .info
        .files
        .iter()
        .filter(|file| new.selected.contains(&file.index))
        .map(|file| file.size)
        .sum();
    db::set_progress(&tx, new.id, 0, Some(size), 0, None)?;
    tx.execute(
        "INSERT INTO torrents (download_id, info_hash, metainfo, folder, selected, without_vpn) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            new.id,
            new.info.hash,
            new.bytes,
            new.folder,
            serde_json::to_string(new.selected).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
            new.without_vpn
        ],
    )?;
    tx.commit()
}

/// The `.torrent` file and the folder of a download, if it is a torrent.
pub fn metainfo(conn: &Connection, id: &str) -> rusqlite::Result<Option<(Vec<u8>, String)>> {
    conn.query_row(
        "SELECT metainfo, folder FROM torrents WHERE download_id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

/// Adds the torrent part to the downloads that have one.
pub fn attach(conn: &Connection, items: &mut [Download]) -> rusqlite::Result<()> {
    let settings = settings(conn)?;
    let mut rows = conn.prepare(
        "SELECT uploaded, seeding_seconds, seeding_limit, ratio, stopped FROM torrents WHERE download_id = ?1",
    )?;
    for item in items.iter_mut().filter(|item| item.engine == ENGINE) {
        let size = item.total.unwrap_or_default();
        item.torrent = rows
            .query_row([&item.id], |row| {
                let limit = Limit::parse(&row.get::<_, String>(2)?);
                let (ratio_limit, seconds_limit) = limits(limit, row.get(3)?, &settings);
                let uploaded = row.get(0)?;
                Ok(Torrent {
                    activity: Activity::Idle,
                    peers: 0,
                    upload_speed: 0,
                    uploaded,
                    ratio: ratio(uploaded, size),
                    seeding_seconds: row.get(1)?,
                    limit,
                    ratio_limit,
                    seconds_limit,
                    stopped: row.get(4)?,
                })
            })
            .optional()?;
    }
    Ok(())
}

/// Starts queued torrents, oldest first, while fewer than `parallel` download.
pub fn start_queued(conn: &Connection, parallel: usize) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE downloads SET status = 'running' WHERE id IN (
           SELECT id FROM downloads WHERE engine = ?1 AND status = 'queued'
           ORDER BY created_at, rowid
           LIMIT max(0, ?2 - (SELECT count(*) FROM downloads WHERE engine = ?1 AND status = 'running')))",
        params![ENGINE, parallel as i64],
    )
}

/// Every torrent that downloads or seeds.
pub fn wanted(conn: &Connection) -> rusqlite::Result<Vec<Wanted>> {
    let settings = settings(conn)?;
    let wanted = |row: &Row| {
        let limit = Limit::parse(&row.get::<_, String>(9)?);
        let (ratio_limit, seconds_limit) = limits(limit, row.get(10)?, &settings);
        Ok(Wanted {
            id: row.get(0)?,
            hash: row.get(1)?,
            folder: row.get(2)?,
            selected: serde_json::from_str(&row.get::<_, String>(3)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, e.into())
            })?,
            without_vpn: row.get(4)?,
            seeding: row.get(5)?,
            size: row.get(6)?,
            uploaded: row.get(7)?,
            seeding_seconds: row.get(8)?,
            ratio_limit,
            seconds_limit,
        })
    };
    conn.prepare(
        "SELECT d.id, t.info_hash, t.folder, t.selected, t.without_vpn, d.status = 'done', coalesce(d.total, 0),
                t.uploaded, t.seeding_seconds, t.seeding_limit, t.ratio
         FROM torrents t JOIN downloads d ON d.id = t.download_id
         WHERE d.status = 'running' OR (d.status = 'done' AND t.stopped IS NULL)
         ORDER BY d.created_at, d.rowid",
    )?
    .query_map([], wanted)?
    .collect()
}

pub fn save_seeding(
    conn: &Connection,
    id: &str,
    uploaded: i64,
    seconds: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE torrents SET uploaded = ?2, seeding_seconds = ?3 WHERE download_id = ?1",
        params![id, uploaded, seconds],
    )?;
    Ok(())
}

pub fn set_stopped(conn: &Connection, id: &str, why: Option<Stopped>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE torrents SET stopped = ?2 WHERE download_id = ?1",
        params![id, why.map(Stopped::as_str)],
    )?;
    Ok(())
}

pub fn set_limit(
    conn: &Connection,
    id: &str,
    limit: Limit,
    ratio: Option<f64>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE torrents SET seeding_limit = ?2, ratio = ?3 WHERE download_id = ?1",
        params![id, limit.as_str(), ratio],
    )?;
    Ok(())
}

pub fn allow_without_vpn(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE torrents SET without_vpn = 1 WHERE download_id = ?1",
        [id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Connection {
        let conn = Connection::open_in_memory().expect("db");
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .expect("pragma");
        crate::db::tests::migrate_for_tests(&conn);
        conn
    }

    fn add(conn: &mut Connection, id: &str) {
        let info = Metainfo::parse(
            format!("d4:infod6:lengthi100e4:name1:{id}12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee").as_bytes(),
        )
        .expect("torrent");
        let new = New {
            id,
            info: &info,
            bytes: b"bytes",
            folder: "",
            selected: &[0],
            without_vpn: false,
            incognito: false,
        };
        insert(conn, &new).expect("insert");
    }

    fn status(conn: &Connection, id: &str) -> String {
        db::get(conn, id).expect("get").expect("row").status
    }

    #[test]
    fn only_the_allowed_number_downloads_and_seeding_takes_no_place() {
        let mut conn = memory();
        for id in ["a", "b", "c", "d"] {
            add(&mut conn, id);
        }
        assert_eq!(start_queued(&conn, 2).expect("start"), 2);
        assert_eq!(start_queued(&conn, 2).expect("start"), 0);
        assert_eq!(
            (status(&conn, "b"), status(&conn, "c")),
            ("running".into(), "queued".into())
        );
        db::finish(&mut conn, "a", &[], None).expect("finish");
        assert_eq!(start_queued(&conn, 2).expect("start"), 1);
        assert_eq!(status(&conn, "c"), "running");
        let found: Vec<_> = wanted(&conn)
            .expect("wanted")
            .into_iter()
            .map(|w| (w.id, w.seeding))
            .collect();
        assert_eq!(
            found,
            [("a".into(), true), ("b".into(), false), ("c".into(), false)]
        );
        set_stopped(&conn, "a", Some(Stopped::User)).expect("stop");
        assert_eq!(wanted(&conn).expect("wanted").len(), 2);
    }

    #[test]
    fn the_web_queue_never_takes_a_torrent() {
        let mut conn = memory();
        add(&mut conn, "a");
        assert_eq!(db::next_queued(&conn).expect("next"), None);
    }

    #[test]
    fn each_torrent_shows_the_limits_that_apply_to_it() {
        let mut conn = memory();
        add(&mut conn, "a");
        let shown = |conn: &Connection| {
            let torrent = db::get(conn, "a").expect("get").expect("row").torrent;
            let torrent = torrent.expect("torrent");
            (torrent.ratio_limit, torrent.seconds_limit)
        };
        assert_eq!(shown(&conn), (Some(2.0), Some(7 * SECONDS_PER_DAY)));
        set_limit(&conn, "a", Limit::Own, Some(3.5)).expect("own");
        assert_eq!(shown(&conn), (Some(3.5), None));
        set_limit(&conn, "a", Limit::None, None).expect("none");
        assert_eq!(shown(&conn), (None, None));
    }

    #[test]
    fn settings_are_kept_and_checked() {
        let conn = memory();
        let mut new = settings(&conn).expect("settings");
        assert!(new.ask_without_vpn && new.is_valid());
        new.ratio = None;
        new.upload_limit = Some(LOWEST_SPEED);
        assert!(new.is_valid());
        set_settings(&conn, &new).expect("save");
        assert_eq!(settings(&conn).expect("settings"), new);
        for wrong in [
            Settings {
                ratio: Some(0.0),
                ..new.clone()
            },
            Settings {
                ratio: Some(f64::NAN),
                ..new.clone()
            },
            Settings {
                days: Some(0),
                ..new.clone()
            },
            Settings {
                download_limit: Some(16_000),
                ..new.clone()
            },
        ] {
            assert!(!wrong.is_valid(), "{wrong:?}");
        }
    }

    #[test]
    fn removing_the_download_removes_the_torrent() {
        let mut conn = memory();
        add(&mut conn, "a");
        let hash = wanted_hash(&conn);
        assert!(exists(&conn, &hash).expect("exists"));
        db::delete(&conn, "a").expect("delete");
        assert!(!exists(&conn, &hash).expect("exists"));
        assert!(metainfo(&conn, "a").expect("metainfo").is_none());
    }

    fn wanted_hash(conn: &Connection) -> String {
        start_queued(conn, 1).expect("start");
        wanted(conn).expect("wanted").remove(0).hash
    }
}
