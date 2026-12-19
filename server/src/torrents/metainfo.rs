//! Reads a `.torrent` file and decides where its files go.

use std::collections::{BTreeSet, HashSet};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use librqbit::torrent_from_bytes;
use serde::Serialize;
use url::form_urlencoded;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// Its position in the torrent, which the choice of files refers to.
    pub index: usize,
    pub path: String,
    pub size: u64,
}

/// The most trackers kept in a magnet link. Some torrents name hundreds, and
/// the link is in every list of downloads the page reads.
const TRACKERS: usize = 20;

#[derive(Debug, PartialEq)]
pub struct Metainfo {
    pub hash: String,
    /// The magnet link that finds the torrent again. It names the trackers,
    /// except those of a private torrent, whose address identifies its user.
    pub magnet: String,
    pub name: String,
    /// Without the padding files some torrents hold, which are never saved.
    pub files: Vec<Entry>,
    /// One file without a folder around it.
    single: bool,
}

impl Metainfo {
    /// Returns `None` for anything but a torrent whose files stay inside the
    /// folder they are saved in.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let torrent = torrent_from_bytes(bytes).ok()?;
        let hash = torrent.info_hash.as_string();
        let mut magnet = format!("magnet:?xt=urn:btih:{hash}");
        if !torrent.info.data.private {
            let trackers = torrent.iter_announce();
            let trackers = trackers.filter_map(|link| std::str::from_utf8(link.as_ref()).ok());
            for link in trackers.filter(|link| !link.is_empty()).take(TRACKERS) {
                magnet.push_str("&tr=");
                magnet.extend(form_urlencoded::byte_serialize(link.as_bytes()));
            }
        }
        let info = torrent.info.data.validate().ok()?;
        let mut files = Vec::new();
        for (index, file) in info.iter_file_details().enumerate() {
            if file.attrs().padding {
                continue;
            }
            let path = file.filename.to_pathbuf();
            if !is_inside(&path) {
                return None;
            }
            files.push(Entry {
                index,
                path: path.to_str()?.to_string(),
                size: file.len,
            });
        }
        let name = info
            .name()
            .map(|name| name.into_owned())
            .filter(|name| is_inside(Path::new(name)))
            .unwrap_or_else(|| "Torrent".into());
        (!files.is_empty()).then_some(Metainfo {
            hash,
            magnet,
            name,
            files,
            single: info.info().files.is_none(),
        })
    }

    /// Takes a free place in the download folder and returns the folder of
    /// this torrent in it. A single file goes directly in the download folder
    /// unless its name is taken. Creating the place is what reserves it. Names
    /// in `held` belong to another download even when nothing is there.
    pub fn reserve(&self, downloads: &Path, held: &HashSet<String>) -> std::io::Result<String> {
        let single = self.files.first().filter(|_| self.single);
        if let Some(file) = single.filter(|file| !held.contains(&file.path)) {
            let created = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(downloads.join(&file.path));
            match created {
                Ok(_) => return Ok(String::new()),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        for n in 1..10_000 {
            let folder = match n {
                1 if self.single => continue,
                1 => self.name.clone(),
                n => format!("{} ({n})", self.name),
            };
            if held.contains(&folder) {
                continue;
            }
            match std::fs::create_dir(downloads.join(&folder)) {
                Ok(()) => return Ok(folder),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(std::io::Error::other("no free name for the torrent"))
    }

    /// Deletes the files `which` picks and the folders that leaves empty.
    /// Files one-dl did not write stay. Returns the errors it met.
    pub fn delete_files(
        &self,
        downloads: &Path,
        folder: &str,
        which: impl Fn(&Entry) -> bool,
    ) -> Vec<std::io::Error> {
        let root = downloads.join(folder);
        let mut errors = Vec::new();
        let mut folders = BTreeSet::new();
        for file in self.files.iter().filter(|file| which(file)) {
            let path = root.join(&file.path);
            folders.extend(
                path.ancestors()
                    .skip(1)
                    .take_while(|dir| *dir != downloads)
                    .map(PathBuf::from),
            );
            match std::fs::remove_file(&path) {
                Err(error) if error.kind() != ErrorKind::NotFound => errors.push(error),
                _ => {}
            }
        }
        // A folder sorts before what it holds, so the reverse is deepest first.
        for dir in folders.iter().rev() {
            match std::fs::remove_dir(dir) {
                Err(error)
                    if !matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty
                    ) =>
                {
                    errors.push(error)
                }
                _ => {}
            }
        }
        errors
    }
}

/// A relative path of plain names: no `..`, no root, not empty.
fn is_inside(path: &Path) -> bool {
    path.components().next().is_some()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A torrent of `files` (path and content) named `name`, as a program
    /// that makes torrents writes it.
    pub async fn torrent(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let source = dir.join(name);
        for (path, content) in files {
            let path = if path.is_empty() {
                source.clone()
            } else {
                source.join(path)
            };
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, content).expect("file");
        }
        let options = librqbit::CreateTorrentOptions {
            piece_length: Some(16 * 1024),
            ..Default::default()
        };
        let spawner = librqbit::spawn_utils::BlockingSpawner::new(1);
        librqbit::create_torrent(&source, options, &spawner)
            .await
            .expect("torrent")
            .as_bytes()
            .expect("bytes")
            .to_vec()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reads_the_name_and_the_files() {
        let dir = tempfile::tempdir().expect("dir");
        let bytes = torrent(
            dir.path(),
            "Spring",
            &[("a.mp4", b"12345"), ("sub/b.srt", b"1")],
        )
        .await;
        let mut found = Metainfo::parse(&bytes).expect("torrent");
        found.files.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(found.name, "Spring");
        let files: Vec<_> = found
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.size))
            .collect();
        assert_eq!(files, [("a.mp4", 5), ("sub/b.srt", 1)]);
        assert_eq!(found.hash.len(), 40);
    }

    #[test]
    fn the_magnet_link_names_the_trackers_of_a_public_torrent() {
        let magnet = |private: &str| {
            let bytes = format!(
                "d8:announce21:udp://a.example:1/ann13:announce-listll21:udp://a.example:1/annel20:http://b.example/?k=ee4:infod6:lengthi1e4:name1:n12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaa{private}ee"
            );
            Metainfo::parse(bytes.as_bytes()).expect("torrent").magnet
        };
        let link = magnet("");
        let read = librqbit::Magnet::parse(&link).expect("magnet");
        assert_eq!(
            read.trackers,
            ["udp://a.example:1/ann", "http://b.example/?k="]
        );
        assert!(!magnet("7:privatei1e").contains("&tr="));
    }

    #[test]
    fn refuses_what_is_not_a_torrent_and_paths_that_leave_the_folder() {
        assert_eq!(Metainfo::parse(b"<html>"), None);
        let with_path = |part: &str| {
            format!(
                "d4:infod5:filesld6:lengthi1e4:pathl{}:{part}1:aeee4:name1:n12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee",
                part.len()
            )
        };
        assert!(Metainfo::parse(with_path("ok").as_bytes()).is_some());
        for part in ["..", "/etc", "a/../.."] {
            assert_eq!(Metainfo::parse(with_path(part).as_bytes()), None, "{part}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_taken_name_never_overwrites_the_file_already_there() {
        let source = tempfile::tempdir().expect("dir");
        let downloads = tempfile::tempdir().expect("dir");
        let place = downloads.path();
        let none = HashSet::new();
        let bytes = torrent(source.path(), "Clip.mp4", &[("", b"new")]).await;
        let single = Metainfo::parse(&bytes).expect("torrent");
        std::fs::write(place.join("Clip.mp4"), b"old").expect("file");
        assert_eq!(single.reserve(place, &none).expect("place"), "Clip.mp4 (2)");
        assert_eq!(std::fs::read(place.join("Clip.mp4")).expect("read"), b"old");
        std::fs::remove_file(place.join("Clip.mp4")).expect("remove");
        assert_eq!(single.reserve(place, &none).expect("place"), "");

        let bytes = torrent(source.path(), "Spring", &[("a", b"1"), ("b", b"2")]).await;
        let folder = Metainfo::parse(&bytes).expect("torrent");
        assert_eq!(folder.reserve(place, &none).expect("place"), "Spring");
        assert_eq!(folder.reserve(place, &none).expect("place"), "Spring (2)");

        // The files of both were moved away, and their rows are still there.
        std::fs::remove_file(place.join("Clip.mp4")).expect("remove");
        std::fs::remove_dir(place.join("Spring")).expect("remove");
        let held = ["Clip.mp4", "Spring"].map(String::from).into();
        assert_eq!(single.reserve(place, &held).expect("place"), "Clip.mp4 (3)");
        assert_eq!(folder.reserve(place, &held).expect("place"), "Spring (3)");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deleting_keeps_files_one_dl_did_not_write() {
        let source = tempfile::tempdir().expect("dir");
        let files: [(&str, &[u8]); 2] = [("a.mp4", b"1"), ("sub/b.srt", b"2")];
        let bytes = torrent(source.path(), "Spring", &files).await;
        let found = Metainfo::parse(&bytes).expect("torrent");
        let downloads = source.path();
        std::fs::write(downloads.join("Spring/mine.txt"), b"mine").expect("file");
        assert!(found.delete_files(downloads, "Spring", |_| true).is_empty());
        assert!(!downloads.join("Spring/sub").exists());
        assert!(!downloads.join("Spring/a.mp4").exists());
        assert!(downloads.join("Spring/mine.txt").exists());
        std::fs::remove_file(downloads.join("Spring/mine.txt")).expect("remove");
        assert!(found.delete_files(downloads, "Spring", |_| true).is_empty());
        assert!(!downloads.join("Spring").exists());
        assert!(downloads.exists());
    }
}
