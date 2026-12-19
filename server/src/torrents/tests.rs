//! These run two real torrent programs on this machine, one-dl and a bare
//! library session, that exchange files over the loopback network.

use std::net::Ipv4Addr;
use std::path::Path;

use super::metainfo::tests::torrent;
use super::store::Limit;
use super::*;

const CLIP: &[u8] = &[7; 40_000];
const NOTES: &[u8] = &[9; 30_000];

fn setup(root: &Path, change: impl FnOnce(&mut Torrents)) -> Queue {
    let mut queue = crate::queue::tests::fake_queue(root);
    let torrents = Arc::get_mut(&mut queue.torrents).expect("not shared yet");
    torrents.discover = false;
    change(torrents);
    queue
}

/// Another person's torrent program, with `folder` as its downloads.
async fn other(folder: &Path, bytes: &[u8], peers: Vec<SocketAddr>) -> (Arc<Session>, SocketAddr) {
    let options = SessionOptions {
        dht: None,
        disable_local_service_discovery: true,
        listen: Some(ListenerOptions {
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let session = Session::new_with_opts(folder.into(), options)
        .await
        .expect("session");
    let add = AddTorrentOptions {
        overwrite: true,
        initial_peers: Some(peers),
        ..Default::default()
    };
    session
        .add_torrent(AddTorrent::from_bytes(bytes.to_vec()), Some(add))
        .await
        .expect("add");
    let address = session.listen_addr().expect("address");
    (session, address)
}

async fn item(queue: &Queue, id: &str, what: &str, check: impl Fn(&Download) -> bool) -> Download {
    for _ in 0..300 {
        let mut items = db::list(&queue.db()).expect("list");
        queue.torrents.overlay(&mut items);
        if let Some(item) = items.into_iter().find(|item| item.id == id && check(item)) {
            return item;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never {what}: {:?}", db::get(&queue.db(), id));
}

fn stopped(item: &Download) -> Option<&str> {
    item.torrent.as_ref().and_then(|t| t.stopped.as_deref())
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_the_chosen_file_seeds_it_and_removes_it() {
    let root = tempfile::tempdir().expect("dir");
    let theirs = tempfile::tempdir().expect("dir");
    let files = [("clip.mp4", CLIP), ("notes.txt", NOTES)];
    let bytes = torrent(theirs.path(), "Spring", &files).await;
    let (_seeder, address) = other(theirs.path(), &bytes, vec![]).await;
    let queue = setup(root.path(), |t| t.peers = vec![address]);
    let shutdown = CancellationToken::new();
    let runner = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));

    let draft = queue.read_torrent(bytes.clone()).expect("draft");
    let clip = draft.files.iter().find(|f| f.path == "clip.mp4");
    let chosen = [clip.expect("clip").index];
    assert_eq!(
        queue.add_torrent(&draft.hash, &chosen, false, false).await,
        Err(Refusal::NeedsConsent)
    );
    let added = queue.add_torrent(&draft.hash, &chosen, true, false).await;
    let id = added.expect("added").id;
    let done = item(&queue, &id, "done", |item| item.status == "done").await;
    assert_eq!(
        (done.title.as_deref(), done.files),
        (
            Some("Spring"),
            vec![File {
                path: "Spring/clip.mp4".into(),
                size: CLIP.len() as i64
            }]
        )
    );
    let saved = root.path().join("downloads/Spring");
    assert_eq!(std::fs::read(saved.join("clip.mp4")).expect("clip"), CLIP);
    assert!(!saved.join("notes.txt").exists(), "not chosen");
    assert!(!queue.torrents.reachable());

    // Someone who has nothing takes the file from one-dl.
    let ours = {
        let open = queue.torrents.open.lock().await;
        let session = &open.as_ref().expect("seeding").session;
        session.listen_addr().expect("address").port()
    };
    let empty = tempfile::tempdir().expect("dir");
    let here = (Ipv4Addr::LOCALHOST, ours).into();
    let (_leecher, _) = other(empty.path(), &bytes, vec![here]).await;
    let seeding = item(&queue, &id, "uploading", |item| {
        item.torrent.as_ref().is_some_and(|t| t.uploaded > 0)
    })
    .await;
    let seeding = seeding.torrent.expect("torrent");
    assert!(seeding.ratio > 0.0 && seeding.activity == Activity::Active);
    assert!(queue.torrents.reachable(), "the other program connected");

    // A restart keeps what it gave back and goes on seeding.
    shutdown.cancel();
    runner.await.expect("runner");
    let kept = db::get(&queue.db(), &id).expect("get").expect("row");
    let kept = kept.torrent.expect("torrent").uploaded;
    assert!(kept >= seeding.uploaded);
    let shutdown = CancellationToken::new();
    let runner = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));
    let active = |item: &Download| {
        let torrent = item.torrent.as_ref().expect("torrent");
        torrent.activity == Activity::Active && torrent.uploaded >= kept
    };
    item(&queue, &id, "seeding after the restart", active).await;

    store::set_limit(&queue.db(), &id, Limit::Own, Some(0.01)).expect("limit");
    let ended = item(&queue, &id, "stopped", |item| stopped(item).is_some()).await;
    assert_eq!(stopped(&ended), Some("ratio"));
    assert!(ended.torrent.expect("torrent").uploaded > 0, "kept");

    // Started again, then removed while it seeds.
    store::set_limit(&queue.db(), &id, Limit::None, None).expect("limit");
    store::set_stopped(&queue.db(), &id, None).expect("again");
    queue.wake();
    item(&queue, &id, "seeding again", active).await;
    assert!(queue.remove(&id).await.expect("remove"));
    assert!(!saved.exists());
    let left = queue
        .torrents
        .open
        .lock()
        .await
        .as_ref()
        .map(|open| open.session.with_torrents(|all| all.count()));
    assert_eq!(left.unwrap_or(0), 0, "nobody can download it any more");
    queue.wake();
    shutdown.cancel();
    runner.await.expect("runner");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_magnet_contacts_no_one_before_the_consent() {
    let root = tempfile::tempdir().expect("dir");
    let theirs = tempfile::tempdir().expect("dir");
    let bytes = torrent(theirs.path(), "Clip.mp4", &[("", CLIP)]).await;
    let (_seeder, address) = other(theirs.path(), &bytes, vec![]).await;
    let queue = setup(root.path(), |t| t.peers = vec![address]);
    let hash = Metainfo::parse(&bytes).expect("torrent").hash;
    let link = format!("magnet:?xt=urn:btih:{hash}");

    assert_eq!(
        queue.read_magnet(&link, false).await,
        Err(Refusal::NeedsConsent)
    );
    assert!(queue.torrents.open.lock().await.is_none(), "nothing opened");
    let draft = queue.read_magnet(&link, true).await.expect("draft");
    assert_eq!(
        (draft.hash, draft.name.as_str(), draft.files.len()),
        (hash, "Clip.mp4", 1)
    );
    for wrong in ["https://a.b/c.torrent", "magnet:?dn=x", "magnet", ""] {
        assert_eq!(
            queue.read_magnet(wrong, true).await,
            Err(Refusal::NotAMagnet),
            "{wrong}"
        );
    }
    // With nothing to download or read, the library closes.
    assert!(!queue.tick(Duration::ZERO, false).await.expect("tick"));
    assert!(queue.torrents.open.lock().await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_torrent_waits_while_the_vpn_is_off_and_runs_through_it_when_on() {
    let root = tempfile::tempdir().expect("dir");
    let theirs = tempfile::tempdir().expect("dir");
    let files = [("clip.mp4", CLIP), ("notes.txt", NOTES)];
    let bytes = torrent(theirs.path(), "Spring", &files).await;
    let (_seeder, address) = other(theirs.path(), &bytes, vec![]).await;
    let interfaces = root.path().join("net");
    let flags = interfaces.join("lo/flags");
    std::fs::create_dir_all(interfaces.join("lo")).expect("dir");
    std::fs::write(&flags, "0x1008\n").expect("down");
    let index = interfaces.join("lo/ifindex");
    std::fs::write(&index, "1\n").expect("index");
    let queue = setup(root.path(), |t| {
        t.peers = vec![address];
        t.interface = Some("lo".into());
        t.interfaces = interfaces;
    });
    let draft = queue.read_torrent(bytes).expect("draft");
    let notes = draft.files.iter().find(|f| f.path == "notes.txt");
    let chosen = [1 - notes.expect("notes").index];
    let added = queue.add_torrent(&draft.hash, &chosen, false, false).await;
    let id = added.expect("no consent needed").id;
    let link = format!("magnet:?xt=urn:btih:{}", "a".repeat(40));
    assert_eq!(queue.read_magnet(&link, true).await, Err(Refusal::VpnOff));

    assert!(queue.tick(Duration::ZERO, false).await.expect("tick"));
    assert!(queue.torrents.open.lock().await.is_none());
    let waiting = item(&queue, &id, "running", |item| item.status == "running").await;
    assert_eq!(
        waiting.torrent.map(|t| t.activity),
        Some(Activity::WaitingForVpn)
    );

    std::fs::write(&flags, "0x1009\n").expect("up");
    let shutdown = CancellationToken::new();
    let runner = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));
    item(&queue, &id, "done", |item| item.status == "done").await;

    // The VPN reconnects between two looks: a new interface, never seen off.
    std::fs::write(&index, "2\n").expect("new index");
    let notes = root.path().join("downloads/Spring/notes.txt");
    let mut tidy = false;
    for _ in 0..300 {
        let reopened = {
            let open = queue.torrents.open.lock().await;
            open.as_ref().is_some_and(|open| open.vpn == Vpn::On(2))
        };
        tidy = reopened && !notes.exists();
        if tidy {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(tidy, "the file not chosen came back and stayed");

    std::fs::write(&flags, "0x1008\n").expect("down again");
    let seeding = item(&queue, &id, "waiting", |item| {
        item.torrent
            .as_ref()
            .is_some_and(|t| t.activity == Activity::WaitingForVpn)
    })
    .await;
    assert_eq!(stopped(&seeding), None, "it goes on when the VPN is back");
    shutdown.cancel();
    runner.await.expect("runner");
}

/// Adds a torrent of one file nobody shares, with or without consent.
async fn lonely(queue: &Queue, root: &Path, name: &str) -> String {
    let bytes = torrent(&root.join("made"), name, &[("", name.as_bytes())]).await;
    let hash = queue.read_torrent(bytes).expect("draft").hash;
    let added = queue.add_torrent(&hash, &[0], true, false).await;
    added.expect("added").id
}

#[tokio::test(flavor = "multi_thread")]
async fn without_consent_nothing_connects_after_the_vpn_is_no_longer_set_up() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let loading = lonely(&queue, root.path(), "a").await;
    let seeding = lonely(&queue, root.path(), "b").await;
    // As if both were added while a VPN was set up.
    queue
        .db()
        .execute("UPDATE torrents SET without_vpn = 0", [])
        .expect("update");
    db::finish(&mut queue.db(), &seeding, &[], None).expect("finish");
    assert!(!queue.tick(Duration::ZERO, false).await.expect("tick"));
    assert!(queue.torrents.open.lock().await.is_none());
    let loading = db::get(&queue.db(), &loading).expect("get").expect("row");
    assert_eq!(
        (loading.status.as_str(), loading.error_kind.as_deref()),
        ("failed", Some("vpn"))
    );
    let seeding = db::get(&queue.db(), &seeding).expect("get").expect("row");
    assert_eq!(stopped(&seeding), Some("vpn"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_finished_torrent_leaves_the_list_when_its_files_are_gone() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let id = lonely(&queue, root.path(), "a").await;
    let files = [File {
        path: "a".into(),
        size: 1,
    }];
    db::finish(&mut queue.db(), &id, &files, None).expect("finish");
    let file = root.path().join("downloads/a");
    std::fs::write(&file, b"a").expect("file");
    queue.remove_missing().await.expect("check");
    assert!(db::get(&queue.db(), &id).expect("get").is_some());
    std::fs::remove_file(&file).expect("cleanup");
    queue.remove_missing().await.expect("check");
    assert!(db::get(&queue.db(), &id).expect("get").is_none());
    assert!(!queue.tick(Duration::ZERO, false).await.expect("tick"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pause_closes_the_torrent_and_moved_files_end_the_seeding() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let id = lonely(&queue, root.path(), "Clip.mp4").await;
    let shutdown = CancellationToken::new();
    let runner = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));
    let active = |item: &Download| {
        item.torrent
            .as_ref()
            .is_some_and(|t| t.activity == Activity::Active)
    };
    item(&queue, &id, "active", active).await;
    db::set_status(&queue.db(), &id, "paused").expect("pause");
    queue.wake();
    item(&queue, &id, "idle", |item| !active(item)).await;

    // The whole file appears while paused, so a full check finishes it.
    let place = root.path().join("downloads/Clip.mp4");
    std::fs::write(&place, "Clip.mp4").expect("file");
    for left in std::fs::read_dir(queue.library_dir()).expect("library") {
        let path = left.expect("entry").path();
        if path.extension().is_some_and(|ext| ext == "bitv") {
            std::fs::remove_file(path).expect("forget the pieces");
        }
    }
    db::set_status(&queue.db(), &id, "queued").expect("resume");
    queue.wake();
    item(&queue, &id, "done", |item| item.status == "done").await;

    std::fs::rename(&place, root.path().join("elsewhere.mp4")).expect("move");
    queue.tick(Duration::ZERO, true).await.expect("tick");
    let ended = item(&queue, &id, "stopped", |item| stopped(item).is_some()).await;
    assert_eq!(stopped(&ended), Some("files"));
    shutdown.cancel();
    runner.await.expect("runner");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_in_use_fails_every_torrent_with_the_reason() {
    let root = tempfile::tempdir().expect("dir");
    let taken = std::net::TcpListener::bind((Ipv6Addr::UNSPECIFIED, 0)).expect("port");
    let port = taken.local_addr().expect("address").port();
    let queue = setup(root.path(), |t| t.port = port);
    let mut ids = Vec::new();
    // Adding them leaves one call to look again, which hides a missing one.
    for n in 0..2 * PARALLEL + 1 {
        ids.push(lonely(&queue, root.path(), &format!("{n}")).await);
    }
    let shutdown = CancellationToken::new();
    let runner = tokio::spawn(queue.clone().run_torrents(shutdown.clone()));
    // Also the last one, which waited for the others to free a place.
    for id in ids {
        let failed = item(&queue, &id, "failed", |item| item.status == "failed").await;
        let error = failed.error.expect("error");
        assert!(error.contains(&port.to_string()), "{error}");
    }
    shutdown.cancel();
    runner.await.expect("runner");
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_torrent_whose_file_was_moved_leaves_the_one_with_the_same_name() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let add = async |content: &[u8]| {
        let bytes = torrent(&root.path().join("made"), "movie.mkv", &[("", content)]).await;
        let hash = queue.read_torrent(bytes).expect("draft").hash;
        queue
            .add_torrent(&hash, &[0], true, false)
            .await
            .expect("added")
    };
    let first = add(b"first").await;
    let downloads = root.path().join("downloads");
    std::fs::rename(downloads.join("movie.mkv"), root.path().join("library.mkv")).expect("move");
    let second = add(b"second").await;
    let stored = |id: &str| {
        store::metainfo(&queue.db(), id)
            .expect("read")
            .expect("row")
    };
    let theirs = downloads.join(stored(&second.id).1).join("movie.mkv");
    std::fs::write(&theirs, b"second").expect("downloaded");
    let (metainfo, folder) = stored(&first.id);
    queue.remove_torrent(&metainfo, &folder).await;
    assert_eq!(std::fs::read(&theirs).expect("still there"), b"second");
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_twice_the_same_torrent_no_file_and_an_unknown_one() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let bytes = torrent(&root.path().join("made"), "a", &[("", b"a")]).await;
    let hash = queue.read_torrent(bytes.clone()).expect("draft").hash;
    assert_eq!(
        queue.add_torrent(&hash, &[5], true, false).await,
        Err(Refusal::NoFiles)
    );
    queue
        .add_torrent(&hash, &[0], true, false)
        .await
        .expect("added");
    assert_eq!(
        queue.add_torrent(&hash, &[0], true, false).await,
        Err(Refusal::Forgotten)
    );
    assert_eq!(queue.read_torrent(bytes), Err(Refusal::AlreadyAdded));
    let link = format!("magnet:?xt=urn:btih:{hash}");
    assert_eq!(
        queue.read_magnet(&link, true).await,
        Err(Refusal::AlreadyAdded)
    );
    assert!(queue.torrents.open.lock().await.is_none(), "asked no one");
    // A page that read it before another one added it.
    assert_eq!(
        queue.add_torrent(&hash, &[0], true, false).await,
        Err(Refusal::AlreadyAdded)
    );
    assert_eq!(
        queue.read_torrent(b"no".to_vec()),
        Err(Refusal::NotATorrent)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn old_drafts_make_room_for_new_ones() {
    let root = tempfile::tempdir().expect("dir");
    let queue = setup(root.path(), |_| {});
    let mut hashes = Vec::new();
    for n in 0..=DRAFTS {
        let name = format!("file {n}");
        let bytes = torrent(root.path(), &name, &[("", name.as_bytes())]).await;
        hashes.push(queue.read_torrent(bytes).expect("draft").hash);
    }
    let kept: Vec<_> = queue
        .torrents
        .drafts()
        .iter()
        .map(|(hash, _)| hash.clone())
        .collect();
    assert_eq!(kept, hashes[1..]);
}

#[test]
fn seeding_ends_at_the_first_limit_reached() {
    let torrent = |ratio_limit, seconds_limit| Wanted {
        id: String::new(),
        hash: String::new(),
        folder: String::new(),
        selected: vec![],
        without_vpn: true,
        seeding: true,
        size: 100,
        uploaded: 0,
        seeding_seconds: 0,
        ratio_limit,
        seconds_limit,
    };
    let both = torrent(Some(2.0), Some(60));
    assert_eq!(reached(&both, 199, 59), None);
    assert_eq!(reached(&both, 200, 0), Some(Stopped::Ratio));
    assert_eq!(reached(&both, 0, 60), Some(Stopped::Time));
    assert_eq!(reached(&torrent(None, None), i64::MAX, i64::MAX), None);
}

#[test]
fn a_vpn_that_is_not_there_is_off() {
    let root = tempfile::tempdir().expect("dir");
    let mut torrents = Torrents::new(None, 0);
    torrents.interfaces = root.path().into();
    assert_eq!(torrents.vpn(), Vpn::Unset);
    torrents.interface = Some("wg0".into());
    assert_eq!(torrents.vpn(), Vpn::Off);
    std::fs::create_dir(root.path().join("wg0")).expect("dir");
    std::fs::write(root.path().join("wg0/ifindex"), "12\n").expect("index");
    std::fs::write(root.path().join("wg0/flags"), "0x91\n").expect("flags");
    assert_eq!(torrents.vpn(), Vpn::On(12));
    let sent = serde_json::to_string(&torrents.vpn()).expect("json");
    assert_eq!(sent, r#""on""#, "what the interface reads");
}
