//! Downloads and seeds torrents with librqbit. The database says which
//! torrents should be open; `tick` makes the library match it, once a second
//! while there is one and on every change. With nothing to do the library is
//! closed, so an idle server talks to no one.

use std::collections::{HashMap, VecDeque};
use std::net::{Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use librqbit::api::TorrentIdOrHash;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerOptions, Magnet,
    ManagedTorrent, ManagedTorrentState, Session, SessionOptions, SessionPersistenceConfig,
    TorrentStatsState,
};
use serde::Serialize;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::db::{self, Download, File};
use crate::queue::Queue;

pub mod api;
mod metainfo;
pub mod store;

use metainfo::{Entry, Metainfo};
use store::{Activity, Settings, Stopped, Wanted};

/// Torrents that download at the same time, apart from the web downloads.
const PARALLEL: usize = 3;
const TICK: Duration = Duration::from_secs(1);
/// How often the uploaded bytes and the seeding time reach the database, and
/// seeding torrents are checked for files that were moved away.
const SAVE_INTERVAL: Duration = Duration::from_secs(30);
/// Longest wait for the file list of a magnet link.
const MAGNET_LIMIT: Duration = Duration::from_secs(2 * 60);
/// Torrents read and not yet confirmed, kept in memory. One person adds them
/// one at a time; the spare ones cover several open pages.
const DRAFTS: usize = 8;

/// Where torrents connect from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vpn {
    /// No VPN is set up: torrents use the server's own address.
    Unset,
    /// The interface is up; the number changes when it is created again, and
    /// the sockets bound to the old one are dead.
    On(#[serde(skip)] u32),
    Off,
}

pub struct Torrents {
    interface: Option<String>,
    port: u16,
    /// `/sys/class/net`, another folder in tests.
    interfaces: PathBuf,
    /// Whether to look for peers on the public network, off in tests.
    discover: bool,
    /// Peers tests connect to.
    peers: Vec<SocketAddr>,
    open: tokio::sync::Mutex<Option<Open>>,
    live: Mutex<HashMap<String, Live>>,
    drafts: Mutex<VecDeque<(String, Vec<u8>)>>,
    /// Magnet links being read, which need the library open.
    reading: AtomicUsize,
    /// A peer connected to our port since the start.
    reachable: AtomicBool,
    wake: Notify,
}

struct Open {
    session: Arc<Session>,
    vpn: Vpn,
}

/// What changes every second in a torrent the library has open.
#[derive(Default)]
struct Live {
    activity: Activity,
    peers: usize,
    upload_speed: u64,
    uploaded: i64,
    seeding: Duration,
    /// The library's own count, which restarts from zero with each start.
    counter: u64,
    /// The files not chosen were deleted since the library opened it.
    tidy: bool,
}

/// Why a torrent could not be read or added.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    NotATorrent,
    NotAMagnet,
    /// No VPN, and the owner has not accepted to go without one.
    NeedsConsent,
    VpnOff,
    /// Nobody sent the file list in time.
    NoPeers,
    /// It was read too long ago, or before a restart.
    Forgotten,
    NoFiles,
    AlreadyAdded,
    Internal(String),
}

impl From<rusqlite::Error> for Refusal {
    fn from(error: rusqlite::Error) -> Self {
        Refusal::Internal(error.to_string())
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Draft {
    pub hash: String,
    pub name: String,
    pub files: Vec<Entry>,
}

impl Torrents {
    pub fn new(interface: Option<String>, port: u16) -> Self {
        Torrents {
            interface,
            port,
            interfaces: "/sys/class/net".into(),
            discover: true,
            peers: Vec::new(),
            open: Default::default(),
            live: Default::default(),
            drafts: Default::default(),
            reading: Default::default(),
            reachable: Default::default(),
            wake: Notify::new(),
        }
    }

    pub fn wake(&self) {
        self.wake.notify_one();
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn reachable(&self) -> bool {
        self.reachable.load(Ordering::Relaxed)
    }

    pub fn vpn(&self) -> Vpn {
        let Some(name) = &self.interface else {
            return Vpn::Unset;
        };
        let read = |file| std::fs::read_to_string(self.interfaces.join(name).join(file)).ok();
        let up = read("flags")
            .and_then(|text| u32::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok())
            .is_some_and(|flags| flags & 1 == 1);
        match read("ifindex").and_then(|text| text.trim().parse().ok()) {
            Some(index) if up => Vpn::On(index),
            _ => Vpn::Off,
        }
    }

    fn live(&self) -> MutexGuard<'_, HashMap<String, Live>> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn drafts(&self) -> MutexGuard<'_, VecDeque<(String, Vec<u8>)>> {
        self.drafts.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts the numbers of this second over the saved ones.
    pub fn overlay(&self, items: &mut [Download]) {
        let live = self.live();
        for item in items {
            let size = item.total.unwrap_or_default();
            if let (Some(torrent), Some(live)) = (&mut item.torrent, live.get(&item.id)) {
                torrent.activity = live.activity;
                torrent.peers = live.peers;
                torrent.upload_speed = live.upload_speed;
                torrent.uploaded = live.uploaded;
                torrent.ratio = store::ratio(live.uploaded, size);
                torrent.seeding_seconds = live.seeding.as_secs() as i64;
            }
        }
    }

    fn draft(&self, bytes: Vec<u8>) -> Result<Draft, Refusal> {
        let info = Metainfo::parse(&bytes).ok_or(Refusal::NotATorrent)?;
        let mut drafts = self.drafts();
        drafts.retain(|(hash, _)| *hash != info.hash);
        if drafts.len() == DRAFTS {
            drafts.pop_front();
        }
        drafts.push_back((info.hash.clone(), bytes));
        Ok(Draft {
            hash: info.hash,
            name: info.name,
            files: info.files,
        })
    }
}

/// Keeps the library open while a magnet link is read.
struct Reading<'a>(&'a Torrents);

impl<'a> Reading<'a> {
    fn new(torrents: &'a Torrents) -> Self {
        torrents.reading.fetch_add(1, Ordering::SeqCst);
        Reading(torrents)
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.reading.fetch_sub(1, Ordering::SeqCst);
        self.0.wake();
    }
}

fn speed_limits(settings: &Settings) -> LimitsConfig {
    LimitsConfig {
        upload_bps: settings.upload_limit.and_then(NonZeroU32::new),
        download_bps: settings.download_limit.and_then(NonZeroU32::new),
    }
}

fn id(hash: &str) -> Result<TorrentIdOrHash, String> {
    TorrentIdOrHash::parse(hash).map_err(|e| format!("{e:#}"))
}

/// Why a torrent that uploaded and seeded this much stops now, if it does.
fn reached(torrent: &Wanted, uploaded: i64, seconds: i64) -> Option<Stopped> {
    if torrent
        .ratio_limit
        .is_some_and(|limit| store::ratio(uploaded, torrent.size) >= limit)
    {
        Some(Stopped::Ratio)
    } else if torrent.seconds_limit.is_some_and(|limit| seconds >= limit) {
        Some(Stopped::Time)
    } else {
        None
    }
}

impl Queue {
    /// Reads a `.torrent` file. Connects to no one.
    pub fn read_torrent(&self, bytes: Vec<u8>) -> Result<Draft, Refusal> {
        let draft = self.torrents.draft(bytes)?;
        self.is_new(&draft.hash)?;
        Ok(draft)
    }

    fn is_new(&self, hash: &str) -> Result<(), Refusal> {
        let known = store::exists(&self.db(), hash)?;
        (!known).then_some(()).ok_or(Refusal::AlreadyAdded)
    }

    /// Asks the peers of a magnet link for its file list. They see the
    /// address one-dl connects from, so this needs the same consent as the
    /// download.
    pub async fn read_magnet(&self, link: &str, without_vpn: bool) -> Result<Draft, Refusal> {
        let link = url::Url::parse(link.trim())
            .ok()
            .filter(|url| url.scheme() == "magnet")
            .ok_or(Refusal::NotAMagnet)?;
        let hash = Magnet::parse(link.as_str())
            .ok()
            .and_then(|magnet| magnet.as_id20())
            .ok_or(Refusal::NotAMagnet)?;
        self.is_new(&hash.as_string())?;
        self.consent(without_vpn)?;
        let vpn = self.torrents.vpn();
        if vpn == Vpn::Off {
            return Err(Refusal::VpnOff);
        }
        let _reading = Reading::new(&self.torrents);
        let session = {
            let mut open = self.torrents.open.lock().await;
            self.open(&mut open, vpn).await.map_err(Refusal::Internal)?
        };
        let options = AddTorrentOptions {
            list_only: true,
            initial_peers: Some(self.torrents.peers.clone()),
            ..Default::default()
        };
        let read = session.add_torrent(AddTorrent::from_url(link.as_str()), Some(options));
        match tokio::time::timeout(MAGNET_LIMIT, read).await {
            Ok(Ok(AddTorrentResponse::ListOnly(list))) => {
                self.torrents.draft(list.torrent_bytes.to_vec())
            }
            Ok(Ok(_)) => Err(Refusal::AlreadyAdded),
            Ok(Err(_)) | Err(_) => Err(Refusal::NoPeers),
        }
    }

    /// Whether a torrent may use the server's own address, as it is stored
    /// with it, or a refusal when the owner has to say so first.
    fn consent(&self, without_vpn: bool) -> Result<bool, Refusal> {
        if self.torrents.vpn() != Vpn::Unset {
            return Ok(without_vpn);
        }
        let allowed = without_vpn || !store::settings(&self.db())?.ask_without_vpn;
        allowed.then_some(true).ok_or(Refusal::NeedsConsent)
    }

    /// Queues a torrent read before, with the files at the positions `chosen`.
    pub async fn add_torrent(
        &self,
        hash: &str,
        chosen: &[usize],
        without_vpn: bool,
        incognito: bool,
    ) -> Result<Download, Refusal> {
        let bytes = self
            .torrents
            .drafts()
            .iter()
            .find(|(known, _)| known == hash)
            .map(|(_, bytes)| bytes.clone())
            .ok_or(Refusal::Forgotten)?;
        let info = Metainfo::parse(&bytes).ok_or(Refusal::NotATorrent)?;
        let selected: Vec<usize> = info
            .files
            .iter()
            .map(|file| file.index)
            .filter(|index| chosen.contains(index))
            .collect();
        if selected.is_empty() {
            return Err(Refusal::NoFiles);
        }
        let without_vpn = self.consent(without_vpn)?;
        // Also keeps two requests from adding the same torrent twice.
        let _saving = self.saving.lock().await;
        self.is_new(&info.hash)?;
        let downloads = &self.config.downloads_dir;
        let held = db::held_names(&self.db())?;
        let folder = std::fs::create_dir_all(downloads)
            .and_then(|()| info.reserve(downloads, &held))
            .map_err(|e| Refusal::Internal(e.to_string()))?;
        let new_id = uuid::Uuid::new_v4().to_string();
        let new = store::New {
            id: &new_id,
            info: &info,
            bytes: &bytes,
            folder: &folder,
            selected: &selected,
            without_vpn,
            incognito,
        };
        let saved = {
            let mut conn = self.db();
            store::insert(&mut conn, &new).and_then(|()| db::get(&conn, &new_id))
        };
        let item = match saved {
            Ok(Some(item)) => item,
            result => {
                info.delete_files(downloads, &folder, |_| true);
                let error = result.err().map(|e| e.to_string()).unwrap_or_default();
                return Err(Refusal::Internal(error));
            }
        };
        self.torrents.drafts().retain(|(known, _)| *known != hash);
        self.torrents.wake();
        Ok(item)
    }

    /// Closes a removed torrent and deletes its files. `metainfo` and `folder`
    /// are what the database held.
    pub async fn remove_torrent(&self, metainfo: &[u8], folder: &str) {
        let Some(info) = Metainfo::parse(metainfo) else {
            tracing::error!("[developer] A stored torrent can no longer be read");
            return;
        };
        let open = self.torrents.open.lock().await;
        if let (Some(open), Ok(id)) = (open.as_ref(), id(&info.hash)) {
            if open.session.get(id).is_some() {
                if let Err(error) = open.session.delete(id, false).await {
                    tracing::warn!(%error, "[developer] Could not close a removed torrent");
                }
            }
        }
        let mut errors = info.delete_files(&self.config.downloads_dir, folder, |_| true);
        for extension in ["torrent", "bitv"] {
            let path = self
                .library_dir()
                .join(format!("{}.{extension}", info.hash));
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => errors.push(error),
                _ => {}
            }
        }
        if let Some(error) = errors.first() {
            tracing::warn!(%error, count = errors.len(), "[developer] Could not delete files of a removed torrent");
        }
    }

    /// Where the library notes which pieces each torrent has.
    fn library_dir(&self) -> PathBuf {
        self.config.data_dir.join("torrents")
    }

    /// Keeps the torrents going until `shutdown`.
    pub async fn run_torrents(self, shutdown: CancellationToken) {
        let mut last = Instant::now();
        let mut saved = Instant::now();
        let mut busy = false;
        loop {
            let save = saved.elapsed() >= SAVE_INTERVAL;
            // Time spent with nothing to follow is not seeding time.
            let elapsed = if busy { last.elapsed() } else { Duration::ZERO };
            last = Instant::now();
            busy = match self.tick(elapsed, save).await {
                Ok(busy) => busy,
                Err(error) => {
                    tracing::error!(%error, "[developer] Could not read the torrents");
                    true
                }
            };
            if save {
                saved = Instant::now();
            }
            tokio::select! {
                _ = shutdown.cancelled() => break,
                _ = self.torrents.wake.notified() => {}
                _ = tokio::time::sleep(TICK), if busy => {}
            }
        }
        let ids: Vec<String> = self.torrents.live().keys().cloned().collect();
        for id in ids {
            self.forget(&id);
        }
        close(&mut *self.torrents.open.lock().await).await;
    }

    /// Makes the library match the database. `elapsed` is the time since the
    /// last call. Returns whether there is something to follow.
    async fn tick(&self, elapsed: Duration, save: bool) -> rusqlite::Result<bool> {
        let mut open = self.torrents.open.lock().await;
        let vpn = self.torrents.vpn();
        let (wanted, settings) = self.wanted(vpn)?;
        let gone: Vec<String> = {
            let live = self.torrents.live();
            live.keys()
                .filter(|id| !wanted.iter().any(|w| w.id == **id))
                .cloned()
                .collect()
        };
        for id in gone {
            self.forget(&id);
        }
        let idle = wanted.is_empty() && self.torrents.reading.load(Ordering::SeqCst) == 0;
        if idle || vpn == Vpn::Off {
            close(&mut open).await;
        }
        if vpn == Vpn::Off {
            for torrent in &wanted {
                self.update(torrent, |live| {
                    live.activity = Activity::WaitingForVpn;
                    live.peers = 0;
                    live.upload_speed = 0;
                });
                let received = db::get(&self.db(), &torrent.id)?.map_or(0, |item| item.received);
                self.progress(torrent, received as u64, 0);
            }
            return Ok(!wanted.is_empty());
        }
        if wanted.is_empty() {
            if let Some(open) = open.as_ref() {
                settle(&open.session, &wanted).await;
            }
            return Ok(false);
        }
        let session = match self.open(&mut open, vpn).await {
            Ok(session) => session,
            // The VPN changed since it was read: the next tick sees how.
            Err(_) if self.torrents.vpn() != vpn => return Ok(true),
            Err(error) => {
                tracing::error!(%error, "[developer] The torrent library did not start");
                let message = format!(
                    "Torrents could not start: {error}. Check that nothing else uses port {}.",
                    self.torrents.port
                );
                for torrent in &wanted {
                    self.fail(torrent, &message);
                }
                return Ok(false);
            }
        };
        let limits = speed_limits(&settings);
        if session.ratelimits.get_config() != limits {
            session.ratelimits.set_upload_bps(limits.upload_bps);
            session.ratelimits.set_download_bps(limits.download_bps);
        }
        settle(&session, &wanted).await;
        for torrent in &wanted {
            if let Err(error) = self.follow(&session, torrent, elapsed, save).await {
                self.fail(torrent, &error);
                if let Ok(id) = id(&torrent.hash) {
                    if let Err(error) = session.delete(id, false).await {
                        tracing::debug!(%error, "[developer] A failed torrent was not open");
                    }
                }
            }
        }
        Ok(true)
    }

    /// Starts queued torrents and returns the ones to keep open. Those that
    /// would use the server's own address without the owner's consent stop.
    fn wanted(&self, vpn: Vpn) -> rusqlite::Result<(Vec<Wanted>, Settings)> {
        let conn = self.db();
        let settings = store::settings(&conn)?;
        store::start_queued(&conn, PARALLEL)?;
        let (wanted, refused): (Vec<_>, Vec<_>) =
            store::wanted(&conn)?.into_iter().partition(|torrent| {
                vpn != Vpn::Unset || torrent.without_vpn || !settings.ask_without_vpn
            });
        for torrent in refused {
            // Its place is free for a queued one.
            self.torrents.wake();
            if torrent.seeding {
                store::set_stopped(&conn, &torrent.id, Some(Stopped::Vpn))?;
            } else {
                db::fail(&conn, &torrent.id, "vpn", "No VPN is set up.", None)?;
            }
        }
        Ok((wanted, settings))
    }

    /// The library, started if it is not, for the current state of the VPN.
    async fn open(&self, open: &mut Option<Open>, vpn: Vpn) -> Result<Arc<Session>, String> {
        if let Some(current) = open.as_ref().filter(|current| current.vpn == vpn) {
            return Ok(current.session.clone());
        }
        close(open).await;
        let folder = self.library_dir();
        // The library would reopen the torrents listed here by itself, also
        // the ones that must not connect now. The database decides instead.
        match std::fs::remove_file(folder.join("session.json")) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error.to_string())
            }
            _ => {}
        }
        let settings = store::settings(&self.db()).map_err(|e| e.to_string())?;
        let options = SessionOptions {
            dht: self.torrents.discover.then(|| DhtSessionConfig {
                persistence: None,
                ..Default::default()
            }),
            bind_device_name: self.torrents.interface.clone(),
            fastresume: true,
            persistence: Some(SessionPersistenceConfig::Json {
                folder: Some(folder),
            }),
            listen: Some(ListenerOptions {
                listen_addr: (Ipv6Addr::UNSPECIFIED, self.torrents.port).into(),
                ..Default::default()
            }),
            ratelimits: speed_limits(&settings),
            disable_local_service_discovery: true,
            ..Default::default()
        };
        let session = Session::new_with_opts(self.config.downloads_dir.clone(), options)
            .await
            .map_err(|e| format!("{e:#}"))?;
        *open = Some(Open {
            session: session.clone(),
            vpn,
        });
        Ok(session)
    }

    /// Opens one torrent if needed, and saves what it did since the last time.
    async fn follow(
        &self,
        session: &Arc<Session>,
        torrent: &Wanted,
        elapsed: Duration,
        save: bool,
    ) -> Result<(), String> {
        let found = session.get(id(&torrent.hash)?);
        if torrent.seeding && (save || found.is_none()) && !self.has_files(&torrent.id)? {
            self.stop_seeding(&torrent.id, Stopped::Files);
            return Ok(());
        }
        let handle = match found {
            Some(handle) => {
                if handle.is_paused() {
                    let resumed = session.unpause(&handle).await;
                    resumed.map_err(|e| format!("{e:#}"))?;
                }
                handle
            }
            None => {
                let handle = self.start(session, torrent).await?;
                // The library counts from zero, and creates every file again.
                self.update(torrent, |live| {
                    live.counter = 0;
                    live.tidy = false;
                });
                handle
            }
        };
        if let Some(error) = handle.with_state(|state| match state {
            ManagedTorrentState::Error(error) => Some(format!("{error:#}")),
            _ => None,
        }) {
            return Err(error);
        }
        let stats = handle.stats();
        if let (false, Some(live)) = (self.torrents.reachable(), handle.live()) {
            let peers = live.per_peer_stats_snapshot(Default::default()).peers;
            if peers.values().any(|p| p.counters.incoming_connections > 0) {
                self.torrents.reachable.store(true, Ordering::Relaxed);
            }
        }
        let checking = matches!(stats.state, TorrentStatsState::Initializing { .. });
        let (uploaded, seconds) = self.update(torrent, |live| {
            live.activity = if checking {
                Activity::Checking
            } else {
                Activity::Active
            };
            live.peers = stats
                .live
                .as_ref()
                .map_or(0, |now| now.snapshot.peer_stats.live as usize);
            live.upload_speed = stats
                .live
                .as_ref()
                .map_or(0, |now| now.upload_speed.as_bytes());
            let sent = stats
                .uploaded_bytes
                .checked_sub(live.counter)
                .unwrap_or(stats.uploaded_bytes);
            live.counter = stats.uploaded_bytes;
            live.uploaded += sent as i64;
            if torrent.seeding && !checking {
                live.seeding += elapsed;
            }
            (live.uploaded, live.seeding.as_secs() as i64)
        });
        if checking {
            return Ok(());
        }
        if stats.finished {
            self.finish(torrent)?;
        } else if !torrent.seeding {
            let speed = stats
                .live
                .as_ref()
                .map_or(0, |now| now.download_speed.as_bytes());
            self.progress(torrent, stats.progress_bytes, speed);
        }
        if save {
            store::save_seeding(&self.db(), &torrent.id, uploaded, seconds)
                .map_err(|e| e.to_string())?;
        }
        if torrent.seeding {
            if let Some(why) = reached(torrent, uploaded, seconds) {
                self.stop_seeding(&torrent.id, why);
            }
        }
        Ok(())
    }

    async fn start(
        &self,
        session: &Arc<Session>,
        torrent: &Wanted,
    ) -> Result<Arc<ManagedTorrent>, String> {
        let (bytes, _) = store::metainfo(&self.db(), &torrent.id)
            .map_err(|e| e.to_string())?
            .ok_or("the torrent was removed")?;
        let folder = self.config.downloads_dir.join(&torrent.folder);
        let options = AddTorrentOptions {
            only_files: Some(torrent.selected.clone()),
            // Its place is reserved, so what is there is its own.
            overwrite: true,
            output_folder: Some(
                folder
                    .to_str()
                    .ok_or("the name of the download folder is not valid text")?
                    .to_string(),
            ),
            initial_peers: Some(self.torrents.peers.clone()),
            ..Default::default()
        };
        session
            .add_torrent(AddTorrent::from_bytes(bytes), Some(options))
            .await
            .map_err(|e| format!("{e:#}"))?
            .into_handle()
            .ok_or_else(|| "the torrent did not open".to_string())
    }

    /// Whether the files of a finished torrent are still where it saved them.
    fn has_files(&self, id: &str) -> Result<bool, String> {
        let item = db::get(&self.db(), id).map_err(|e| e.to_string())?;
        Ok(item.is_some_and(|item| {
            item.files.iter().all(|file| {
                std::fs::metadata(self.config.downloads_dir.join(&file.path))
                    .is_ok_and(|found| found.len() == file.size as u64)
            })
        }))
    }

    /// Marks a torrent done, and deletes the files not chosen: the library
    /// creates them, with the bytes they share with a chosen file.
    fn finish(&self, torrent: &Wanted) -> Result<(), String> {
        if self.update(torrent, |live| std::mem::replace(&mut live.tidy, true)) {
            return Ok(());
        }
        let Some((bytes, _)) =
            store::metainfo(&self.db(), &torrent.id).map_err(|e| e.to_string())?
        else {
            return Ok(());
        };
        let info = Metainfo::parse(&bytes).ok_or("the torrent can no longer be read")?;
        let chosen = |file: &Entry| torrent.selected.contains(&file.index);
        let downloads = &self.config.downloads_dir;
        for error in info.delete_files(downloads, &torrent.folder, |file| !chosen(file)) {
            tracing::warn!(%error, "[developer] Could not delete a file that was not chosen");
        }
        if torrent.seeding {
            return Ok(());
        }
        let files: Vec<File> = info
            .files
            .iter()
            .filter(|file| chosen(file))
            .map(|file| File {
                path: PathBuf::from(&torrent.folder)
                    .join(&file.path)
                    .to_string_lossy()
                    .into_owned(),
                size: file.size as i64,
            })
            .collect();
        db::finish(&mut self.db(), &torrent.id, &files, None).map_err(|e| e.to_string())
    }

    fn progress(&self, torrent: &Wanted, received: u64, speed: u64) {
        if torrent.seeding {
            return;
        }
        let total = torrent.size as u64;
        // Whole pieces are counted, which hold a little more than the files.
        let received = received.min(total);
        let eta = (total - received).checked_div(speed);
        let saved = db::set_progress(&self.db(), &torrent.id, received, Some(total), speed, eta);
        if let Err(error) = saved {
            tracing::warn!(%error, "[developer] Could not save the progress of a torrent");
        }
    }

    /// Changes the numbers of a torrent, which start from the saved ones.
    fn update<T>(&self, torrent: &Wanted, change: impl FnOnce(&mut Live) -> T) -> T {
        let mut live = self.torrents.live();
        change(live.entry(torrent.id.clone()).or_insert_with(|| Live {
            uploaded: torrent.uploaded,
            seeding: Duration::from_secs(torrent.seeding_seconds as u64),
            ..Default::default()
        }))
    }

    /// Saves the numbers of a torrent that is no longer open.
    fn forget(&self, id: &str) {
        let Some(live) = self.torrents.live().remove(id) else {
            return;
        };
        let seconds = live.seeding.as_secs() as i64;
        if let Err(error) = store::save_seeding(&self.db(), id, live.uploaded, seconds) {
            tracing::warn!(%error, "[developer] Could not save what a torrent uploaded");
        }
    }

    fn stop_seeding(&self, id: &str, why: Stopped) {
        self.forget(id);
        if let Err(error) = store::set_stopped(&self.db(), id, Some(why)) {
            tracing::warn!(%error, "[developer] Could not save why a torrent stopped");
        }
        self.torrents.wake();
    }

    fn fail(&self, torrent: &Wanted, message: &str) {
        tracing::info!(seeding = torrent.seeding, "[developer] A torrent failed");
        if torrent.seeding {
            self.stop_seeding(&torrent.id, Stopped::Error);
            return;
        }
        self.forget(&torrent.id);
        if let Err(error) = db::fail(&self.db(), &torrent.id, "other", message, None) {
            tracing::error!(%error, "[developer] Could not save the result of a torrent");
        }
        // Its place is free for a queued one.
        self.torrents.wake();
    }
}

async fn close(open: &mut Option<Open>) {
    if let Some(open) = open.take() {
        open.session.stop().await;
    }
}

/// Pauses the open torrents that are not in `wanted`.
async fn settle(session: &Arc<Session>, wanted: &[Wanted]) {
    let open: Vec<_> = session.with_torrents(|all| all.map(|(_, handle)| handle.clone()).collect());
    for handle in open {
        let hash = handle.info_hash().as_string();
        if handle.is_paused() || wanted.iter().any(|torrent| torrent.hash == hash) {
            continue;
        }
        if let Err(error) = session.pause(&handle).await {
            tracing::warn!(%error, "[developer] Could not pause a torrent");
        }
    }
}

#[cfg(test)]
mod tests;
