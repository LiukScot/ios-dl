//! Keeps yt-dlp and gallery-dl up to date. pip installs a new release into a
//! folder of its own under the data folder, and runs use it through
//! `PYTHONPATH`, which Python reads before the packages of the image. The
//! versions of the image stay untouched as the fallback.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::process::Command;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::db;
use crate::queue::Config;
use crate::routing::Engine;

/// Stable releases come out weeks apart, so one check a day is enough.
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// After PyPI could not be reached, often because the network was not up yet.
const RETRY_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Longest wait for one pip or `--version` run. The packages are a few MB.
const RUN_LIMIT: Duration = Duration::from_secs(5 * 60);
/// The folder a release is installed and tried in before it is used.
const NEW: &str = "new";
/// The most characters of pip's errors written to the log.
const LOGGED: usize = 1000;

/// Why the last update of a program did not happen. The interface explains
/// each one; the version in use stays the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Failure {
    /// PyPI did not answer.
    Unreachable,
    /// The file does not match the SHA-256 PyPI publishes.
    Checksum,
    /// The release could not be installed.
    Install,
    /// The release was installed but does not run.
    Broken,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tool {
    #[serde(serialize_with = "engine_name")]
    pub name: Engine,
    /// The version in use, or `None` when the program does not run.
    pub version: Option<String>,
    pub failure: Option<Failure>,
    /// Where the version in use lives; `None` is the one of the image.
    #[serde(skip)]
    folder: Option<PathBuf>,
}

fn engine_name<S: serde::Serializer>(engine: &Engine, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(engine.as_str())
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub tools: Vec<Tool>,
    /// Unix time of the last check in which PyPI answered, since the start.
    pub checked_at: Option<i64>,
    pub checking: bool,
}

pub struct Tools {
    config: Arc<Config>,
    status: Mutex<Status>,
    wake: Notify,
}

/// A release on PyPI, from pip's installation report.
#[derive(Debug, PartialEq)]
struct Release {
    package: String,
    version: String,
    sha256: String,
    requires: Vec<String>,
}

impl Tools {
    pub fn new(config: Arc<Config>) -> Self {
        let tool = |name| Tool {
            name,
            version: None,
            failure: None,
            folder: None,
        };
        Tools {
            config,
            status: Mutex::new(Status {
                tools: vec![tool(Engine::YtDlp), tool(Engine::GalleryDl)],
                checked_at: None,
                checking: false,
            }),
            wake: Notify::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Status> {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn status(&self) -> Status {
        self.lock().clone()
    }

    fn set(&self, engine: Engine, change: impl FnOnce(&mut Tool)) {
        if let Some(tool) = self.lock().tools.iter_mut().find(|t| t.name == engine) {
            change(tool);
        }
    }

    fn get(&self, engine: Engine) -> Option<Tool> {
        self.lock().tools.iter().find(|t| t.name == engine).cloned()
    }

    /// The command that runs the version in use.
    pub fn command(&self, engine: Engine) -> Command {
        let folder = self.get(engine).and_then(|tool| tool.folder);
        command(self.config.program(engine), folder.as_deref())
    }

    fn dir(&self, engine: Engine) -> PathBuf {
        self.config.data_dir.join("tools").join(engine.as_str())
    }

    /// Asks for a check now. Does nothing while one is running.
    pub fn check_now(&self) -> Status {
        let mut status = self.lock();
        if !status.checking {
            status.checking = true;
            self.wake.notify_one();
        }
        status.clone()
    }

    /// Picks the newest version that runs, from the installed ones and the
    /// image, and deletes the others. Call it before any download starts.
    pub async fn restore(&self) {
        for engine in [Engine::YtDlp, Engine::GalleryDl] {
            let program = self.config.program(engine);
            let mut version = version_of(program, None).await;
            let mut active = None;
            let mut installed = self.installed(engine);
            installed.sort_by_key(|(parts, _)| std::cmp::Reverse(parts.clone()));
            for (parts, folder) in installed {
                if version.as_deref().and_then(parse_version) >= Some(parts.clone()) {
                    break;
                }
                let found = version_of(program, Some(&folder)).await;
                if found.as_deref().and_then(parse_version) == Some(parts) {
                    version = found;
                    active = Some(folder);
                    break;
                }
                tracing::warn!(
                    engine = engine.as_str(),
                    "[developer] An installed version does not run any more"
                );
            }
            tracing::info!(
                engine = engine.as_str(),
                version = version.as_deref().unwrap_or("none"),
                updated = active.is_some(),
                "[developer] Version in use"
            );
            self.prune(engine, &[active.as_deref()]).await;
            self.set(engine, |tool| {
                tool.version = version;
                tool.folder = active;
            });
        }
    }

    /// Checks at start, then once a day and on request, until `shutdown`.
    pub async fn run(self: Arc<Self>, shutdown: CancellationToken) {
        loop {
            self.lock().checking = true;
            // Dropping the check kills pip; the next start cleans its folder.
            tokio::select! {
                _ = shutdown.cancelled() => return,
                _ = self.check() => {}
            }
            let status = self.status();
            let unreachable = status
                .tools
                .iter()
                .any(|tool| tool.failure == Some(Failure::Unreachable));
            let wait = if unreachable {
                RETRY_INTERVAL
            } else {
                CHECK_INTERVAL
            };
            tokio::select! {
                _ = shutdown.cancelled() => return,
                _ = self.wake.notified() => {}
                _ = tokio::time::sleep(wait) => {}
            }
        }
    }

    async fn check(&self) {
        let mut answered = true;
        for engine in [Engine::YtDlp, Engine::GalleryDl] {
            let failure = self.update(engine).await.err();
            if let Some(failure) = failure {
                tracing::warn!(
                    engine = engine.as_str(),
                    ?failure,
                    "[developer] An update failed; the version in use stays"
                );
            }
            answered &= failure != Some(Failure::Unreachable);
            self.set(engine, |tool| tool.failure = failure);
        }
        let mut status = self.lock();
        status.checking = false;
        if answered {
            status.checked_at = Some(db::now());
        }
    }

    /// Installs the newest release of `engine`, when it is newer than the
    /// version in use, and switches to it once it runs.
    async fn update(&self, engine: Engine) -> Result<(), Failure> {
        let release = self.lookup(engine.as_str()).await?;
        let wanted = parse_version(&release.version).ok_or(Failure::Install)?;
        let current = self.get(engine);
        let in_use = current.as_ref().and_then(|tool| tool.version.as_deref());
        if in_use.and_then(parse_version) >= Some(wanted.clone()) {
            return Ok(());
        }
        // yt-dlp works only with the exact version of its YouTube scripts.
        let scripts = match pinned(&release.requires, "yt-dlp-ejs") {
            Some(requirement) => Some(self.lookup(&requirement).await?),
            None => None,
        };
        let dir = self.dir(engine);
        let new = dir.join(NEW);
        let folder = dir.join(&release.version);
        self.install(&new, std::iter::once(&release).chain(&scripts))
            .await?;
        let version = version_of(self.config.program(engine), Some(&new)).await;
        if version.as_deref().and_then(parse_version) != Some(wanted) {
            return Err(Failure::Broken);
        }
        let renamed = tokio::fs::rename(&new, &folder).await;
        renamed.map_err(|error| failed(Failure::Install, &error.to_string()))?;
        tracing::info!(
            engine = engine.as_str(),
            version = release.version,
            "[developer] Updated"
        );
        self.set(engine, |tool| {
            tool.version = version;
            tool.folder = Some(folder.clone());
        });
        // A running download may still load code from the previous version.
        let previous = current.and_then(|tool| tool.folder);
        self.prune(engine, &[Some(&folder), previous.as_deref()])
            .await;
        Ok(())
    }

    /// Asks PyPI for the newest stable release that matches `requirement`.
    async fn lookup(&self, requirement: &str) -> Result<Release, Failure> {
        let mut pip = self.pip(&["--dry-run", "--ignore-installed", "--report", "-"]);
        pip.arg(requirement);
        let report = output(pip)
            .await
            .map_err(|error| failed(Failure::Unreachable, &error))?;
        parse_report(&report).ok_or_else(|| {
            failed(
                Failure::Install,
                "pip's report names no release with a SHA-256",
            )
        })
    }

    async fn install(
        &self,
        target: &Path,
        releases: impl Iterator<Item = &Release>,
    ) -> Result<(), Failure> {
        let lines: String = releases
            .map(|r| format!("{}=={} --hash=sha256:{}\n", r.package, r.version, r.sha256))
            .collect();
        let requirements = target.with_extension("txt");
        let prepared = async {
            remove_dir(target).await?;
            tokio::fs::create_dir_all(target).await?;
            tokio::fs::write(&requirements, lines).await
        };
        prepared
            .await
            .map_err(|error| failed(Failure::Install, &error.to_string()))?;
        let mut pip = self.pip(&["--require-hashes", "--target"]);
        pip.arg(target).arg("--requirement").arg(&requirements);
        output(pip).await.map(drop).map_err(|error| {
            let kind = if error.contains("DO NOT MATCH THE HASHES") {
                Failure::Checksum
            } else {
                Failure::Install
            };
            failed(kind, &error)
        })
    }

    fn pip(&self, args: &[&str]) -> Command {
        let mut command = command(&self.config.python, None);
        command
            .args(["-m", "pip", "install", "--quiet", "--no-input"])
            .args(["--disable-pip-version-check", "--no-cache-dir"])
            // Wheels only: a source package would run its code to install.
            .args(["--no-deps", "--only-binary", ":all:"])
            .args(args);
        command
    }

    /// The installed versions of `engine`, with their folders.
    fn installed(&self, engine: Engine) -> Vec<(Vec<u64>, PathBuf)> {
        entries(&self.dir(engine))
            .into_iter()
            .filter_map(|path| Some((parse_version(path.file_name()?.to_str()?)?, path)))
            .collect()
    }

    /// Deletes everything in the folder of `engine` except `keep`.
    async fn prune(&self, engine: Engine, keep: &[Option<&Path>]) {
        for path in entries(&self.dir(engine)) {
            if keep.contains(&Some(path.as_path())) {
                continue;
            }
            let removed = if path.is_dir() {
                remove_dir(&path).await
            } else {
                tokio::fs::remove_file(&path).await
            };
            if let Err(error) = removed {
                tracing::warn!(%error, "[developer] Could not delete an old version");
            }
        }
    }
}

/// Logs why a step failed and returns its kind. The cause comes last, after
/// pip's warnings, so the log keeps the end of a long text.
fn failed(kind: Failure, reason: &str) -> Failure {
    let skip = reason.chars().count().saturating_sub(LOGGED);
    let reason: String = reason.chars().skip(skip).collect();
    tracing::warn!(?kind, reason, "[developer] An update step failed");
    kind
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, "[developer] Could not read the installed versions");
            }
            Vec::new()
        }
    }
}

async fn remove_dir(dir: &Path) -> std::io::Result<()> {
    match tokio::fs::remove_dir_all(dir).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn command(program: &Path, folder: Option<&Path>) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).kill_on_drop(true);
    if let Some(folder) = folder {
        command.env("PYTHONPATH", folder);
    }
    command
}

/// What a program prints, or its errors when it fails.
async fn output(mut command: Command) -> Result<String, String> {
    let done = tokio::time::timeout(RUN_LIMIT, command.output()).await;
    let output = done
        .map_err(|_| "it took too long".to_string())?
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(errors.trim().to_string())
}

async fn version_of(program: &Path, folder: Option<&Path>) -> Option<String> {
    let mut command = command(program, folder);
    command.arg("--version");
    match output(command).await {
        Ok(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        Err(error) => {
            tracing::warn!(
                error,
                "[developer] A download program does not tell its version"
            );
            None
        }
    }
}

/// The numbers of a version, to compare two. yt-dlp prints `2026.03.04` for
/// the release PyPI calls `2026.3.4`. `None` when a part is not a number.
fn parse_version(text: &str) -> Option<Vec<u64>> {
    text.split('.').map(|part| part.parse().ok()).collect()
}

/// `name==1.2.3` from the requirements of a package, when it pins `name`.
fn pinned(requires: &[String], name: &str) -> Option<String> {
    requires.iter().find_map(|line| {
        let requirement = line.split(';').next()?.trim();
        let version = requirement.strip_prefix(name)?.strip_prefix("==")?;
        parse_version(version).map(|_| requirement.to_string())
    })
}

fn parse_report(json: &str) -> Option<Release> {
    #[derive(Deserialize)]
    struct Report {
        install: Vec<Item>,
    }
    #[derive(Deserialize)]
    struct Item {
        metadata: Metadata,
        download_info: DownloadInfo,
    }
    #[derive(Deserialize)]
    struct Metadata {
        name: String,
        version: String,
        #[serde(default)]
        requires_dist: Vec<String>,
    }
    #[derive(Deserialize)]
    struct DownloadInfo {
        archive_info: ArchiveInfo,
    }
    #[derive(Deserialize)]
    struct ArchiveInfo {
        hashes: std::collections::BTreeMap<String, String>,
    }
    let report: Report = serde_json::from_str(json).ok()?;
    let item = report.install.into_iter().next()?;
    let sha256 = item.download_info.archive_info.hashes.get("sha256")?;
    // These values become lines of a requirements file and a folder name.
    let name = &item.metadata.name;
    let valid = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && sha256.len() == 64
        && sha256.chars().all(|c| c.is_ascii_hexdigit())
        && parse_version(&item.metadata.version).is_some();
    valid.then(|| Release {
        package: name.clone(),
        version: item.metadata.version.clone(),
        sha256: sha256.clone(),
        requires: item.metadata.requires_dist,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::tests::script;

    /// Prints the version in `$PYTHONPATH/version`, or the image's one.
    const PROGRAM: &str = r#"#!/bin/sh
if [ -n "$PYTHONPATH" ]; then cat "$PYTHONPATH/version"; else echo 2026.03.04; fi
"#;

    /// A pip that answers from files: `pypi/<requirement>` holds a release's
    /// version, `pypi/mode` how the installation goes.
    const PYTHON: &str = r#"#!/bin/sh
root=$(dirname "$0"); mode=$(cat "$root/pypi/mode" 2>/dev/null); target=""; report=""
while [ $# -gt 0 ]; do
  case "$1" in
    --report) report=1 ;;
    --target) target="$2"; shift ;;
  esac
  last="$1"; shift
done
if [ -n "$report" ]; then
  echo "lookup $last" >> "$root/calls"
  version=$(cat "$root/pypi/$last" 2>/dev/null) || { echo "ERROR: No matching distribution" >&2; exit 1; }
  name=${last%%=*}; sum=$(printf '%064d' 7)
  echo '{"install":[{"metadata":{"name":"'$name'","version":"'$version'","requires_dist":["curl-cffi<0.18; extra == \"x\"","yt-dlp-ejs==0.9.0; extra == \"default\""]},"download_info":{"archive_info":{"hashes":{"sha256":"'$sum'"}}}}]}'
  exit 0
fi
echo "install" >> "$root/calls"
cp "$last" "$root/requirements"
case "$mode" in
  checksum)
    i=0; while [ $i -lt 5 ]; do echo "WARNING: Retrying after connection broken by a timeout, $(printf '%0300d' 0)" >&2; i=$((i+1)); done
    echo "ERROR: THESE PACKAGES DO NOT MATCH THE HASHES FROM THE REQUIREMENTS FILE." >&2; exit 1 ;;
  full) echo "ERROR: No space left on device" >&2; exit 1 ;;
  broken) echo "Traceback" > "$target/version" ;;
  *) head -1 "$last" | sed 's/.*==\([^ ]*\) .*/\1/' > "$target/version" ;;
esac
"#;

    struct Fake {
        root: tempfile::TempDir,
        tools: Arc<Tools>,
    }

    impl Fake {
        /// PyPI has the versions of the image, so there is nothing to update.
        fn new() -> Self {
            let root = tempfile::tempdir().expect("dir");
            let config = Config {
                data_dir: root.path().join("data"),
                downloads_dir: root.path().join("downloads"),
                yt_dlp: script(root.path(), "yt-dlp", PROGRAM),
                gallery_dl: script(root.path(), "gallery-dl", PROGRAM),
                python: script(root.path(), "python3", PYTHON),
                parallel: 1,
                vpn_interface: None,
                torrent_port: 0,
            };
            let fake = Fake {
                tools: Arc::new(Tools::new(Arc::new(config))),
                root,
            };
            fake.publish("yt-dlp", "2026.3.4");
            fake.publish("gallery-dl", "2026.3.4");
            fake.publish("yt-dlp-ejs==0.9.0", "0.9.0");
            fake
        }

        fn publish(&self, name: &str, text: &str) {
            let pypi = self.root.path().join("pypi");
            std::fs::create_dir_all(&pypi).expect("dir");
            std::fs::write(pypi.join(name), text).expect("publish");
        }

        fn installed(&self, version: &str, says: &str) -> PathBuf {
            let folder = self.tools.dir(Engine::YtDlp).join(version);
            std::fs::create_dir_all(&folder).expect("dir");
            std::fs::write(folder.join("version"), says).expect("version");
            folder
        }

        fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.root.path().join(name)).unwrap_or_default()
        }

        fn yt_dlp(&self) -> Tool {
            self.tools.get(Engine::YtDlp).expect("yt-dlp")
        }

        fn folders(&self) -> Vec<String> {
            let mut names: Vec<String> = entries(&self.tools.dir(Engine::YtDlp))
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    #[tokio::test]
    async fn the_same_release_written_with_zeros_is_not_installed_again() {
        let fake = Fake::new();
        fake.tools.restore().await;
        fake.tools.check().await;
        assert_eq!(fake.yt_dlp().version.as_deref(), Some("2026.03.04"));
        assert_eq!(fake.yt_dlp().failure, None);
        assert!(fake.tools.status().checked_at.is_some());
        assert!(
            !fake.read("calls").contains("install"),
            "{}",
            fake.read("calls")
        );
    }

    #[tokio::test]
    async fn a_new_release_is_installed_with_its_scripts_and_used() {
        let fake = Fake::new();
        fake.publish("yt-dlp", "2026.10.1");
        fake.tools.restore().await;
        fake.tools.check().await;
        let tool = fake.yt_dlp();
        assert_eq!(
            (tool.version.as_deref(), tool.failure),
            (Some("2026.10.1"), None)
        );
        let sum = format!("{:064}", 7);
        assert_eq!(
            fake.read("requirements"),
            format!(
                "yt-dlp==2026.10.1 --hash=sha256:{sum}\nyt-dlp-ejs==0.9.0 --hash=sha256:{sum}\n"
            )
        );
        let used = output(fake.tools.command(Engine::YtDlp)).await;
        assert_eq!(used.expect("run").trim(), "2026.10.1");
        assert_eq!(fake.folders(), ["2026.10.1"]);
        let other = fake.tools.get(Engine::GalleryDl).expect("gallery-dl");
        assert_eq!(other.version.as_deref(), Some("2026.03.04"));
    }

    #[tokio::test]
    async fn a_failed_update_keeps_the_version_in_use_and_says_why() {
        for (mode, failure) in [
            ("checksum", Failure::Checksum),
            ("full", Failure::Install),
            ("broken", Failure::Broken),
        ] {
            let fake = Fake::new();
            fake.publish("yt-dlp", "2026.10.1");
            fake.publish("mode", mode);
            fake.tools.restore().await;
            fake.tools.check().await;
            let tool = fake.yt_dlp();
            assert_eq!(tool.failure, Some(failure));
            assert_eq!(tool.version.as_deref(), Some("2026.03.04"));
            assert_eq!(tool.folder, None);
        }
    }

    #[tokio::test]
    async fn an_unreachable_pypi_is_not_a_finished_check() {
        let fake = Fake::new();
        std::fs::remove_dir_all(fake.root.path().join("pypi")).expect("offline");
        fake.tools.restore().await;
        fake.tools.check().await;
        assert_eq!(fake.yt_dlp().failure, Some(Failure::Unreachable));
        assert_eq!(fake.tools.status().checked_at, None);
        fake.publish("yt-dlp", "2026.3.4");
        fake.publish("gallery-dl", "2026.3.4");
        fake.tools.check().await;
        assert_eq!(fake.yt_dlp().failure, None);
        assert!(fake.tools.status().checked_at.is_some());
    }

    #[tokio::test]
    async fn a_restart_uses_the_newest_version_that_runs() {
        let fake = Fake::new();
        fake.installed("2026.10.1", "Traceback");
        let works = fake.installed("2026.9.2", "2026.09.02");
        fake.installed("2026.8.1", "2026.08.01");
        fake.installed(NEW, "half installed");
        fake.tools.restore().await;
        assert_eq!(fake.yt_dlp().version.as_deref(), Some("2026.09.02"));
        assert_eq!(fake.yt_dlp().folder, Some(works));
        assert_eq!(fake.folders(), ["2026.9.2"]);
    }

    #[tokio::test]
    async fn a_newer_image_wins_over_an_older_update() {
        let fake = Fake::new();
        fake.installed("2026.1.1", "2026.01.01");
        fake.tools.restore().await;
        assert_eq!(fake.yt_dlp().version.as_deref(), Some("2026.03.04"));
        assert!(fake.folders().is_empty());
    }

    #[tokio::test]
    async fn an_update_keeps_the_version_a_running_download_may_use() {
        let fake = Fake::new();
        fake.installed("2026.9.2", "2026.09.02");
        fake.publish("yt-dlp", "2026.10.1");
        fake.tools.restore().await;
        fake.tools.check().await;
        assert_eq!(fake.folders(), ["2026.10.1", "2026.9.2"]);
        fake.publish("yt-dlp", "2026.11.1");
        fake.tools.check().await;
        assert_eq!(fake.folders(), ["2026.10.1", "2026.11.1"]);
    }

    #[tokio::test]
    async fn a_request_checks_again_and_shutdown_ends_the_loop() {
        let fake = Fake::new();
        fake.tools.restore().await;
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(fake.tools.clone().run(shutdown.clone()));
        let idle = || async {
            while fake.tools.status().checking || fake.tools.status().checked_at.is_none() {
                tokio::task::yield_now().await;
            }
        };
        let limit = Duration::from_secs(20);
        tokio::time::timeout(limit, idle()).await.expect("first");
        fake.publish("yt-dlp", "2026.10.1");
        assert!(fake.tools.check_now().checking);
        tokio::time::timeout(limit, idle()).await.expect("second");
        assert_eq!(fake.yt_dlp().version.as_deref(), Some("2026.10.1"));
        shutdown.cancel();
        tokio::time::timeout(limit, task)
            .await
            .expect("stops")
            .expect("task");
    }

    #[test]
    fn a_report_that_could_add_requirements_is_refused() {
        let report = |name: &str, version: &str, sum: &str| {
            format!(
                r#"{{"install":[{{"metadata":{{"name":"{name}","version":"{version}"}},"download_info":{{"archive_info":{{"hashes":{{"sha256":"{sum}"}}}}}}}}]}}"#
            )
        };
        let sum = "a".repeat(64);
        assert!(parse_report(&report("yt-dlp", "2026.3.4", &sum)).is_some());
        // The name as gallery-dl's package spells it.
        assert!(parse_report(&report("gallery_dl", "1.32.22", &sum)).is_some());
        assert!(parse_report(&report("yt-dlp", "../../x", &sum)).is_none());
        assert!(parse_report(&report("x\\nevil", "1.0", &sum)).is_none());
        assert!(parse_report(&report("yt-dlp", "2026.3.4", "abc")).is_none());
        assert!(parse_report("not json").is_none());
    }
}
