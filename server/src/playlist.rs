//! Reads the videos of a playlist or a channel, so the user can pick some
//! before they join the queue.

use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::engine::{self, Failure};
use crate::queue::Queue;
use crate::routing::{self, Engine};

/// The most videos shown, and the most links added at once. It holds almost
/// every playlist and keeps a huge channel from filling the queue.
pub const LIMIT: usize = 500;
/// A channel of 300 videos takes about 6 seconds.
const TIMEOUT: Duration = Duration::from_secs(60);
const LOGIN: &str =
    "This site asks for a login. Add your account's cookie in Settings, then try again.";

#[derive(Debug, Serialize, PartialEq)]
pub struct Playlist {
    pub title: Option<String>,
    /// Empty when the link is not a playlist.
    pub entries: Vec<Entry>,
    /// The playlist goes on after the last entry.
    pub more: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Entry {
    pub url: String,
    pub title: Option<String>,
    /// Seconds.
    pub duration: Option<f64>,
}

/// What yt-dlp prints: a video, or a playlist of videos and of playlists, as
/// the tabs of a YouTube channel are.
#[derive(Deserialize)]
struct Node {
    title: Option<String>,
    url: Option<String>,
    webpage_url: Option<String>,
    duration: Option<f64>,
    entries: Option<Vec<Option<Node>>>,
}

fn args(link: &str, cookie_file: Option<&str>) -> Vec<String> {
    let items = format!("1:{}", LIMIT + 1);
    let mut args = vec![
        "--flat-playlist",
        "--yes-playlist",
        "--dump-single-json",
        "--playlist-items",
        &items,
    ];
    if let Some(file) = cookie_file {
        args.extend(["--cookies", file]);
    }
    args.extend(["--", link]);
    args.into_iter().map(String::from).collect()
}

fn name(title: Option<String>) -> Option<String> {
    title.filter(|title| !title.trim().is_empty())
}

fn collect(nodes: Vec<Option<Node>>, found: &mut Vec<Entry>) {
    for node in nodes.into_iter().flatten() {
        if let Some(nested) = node.entries {
            collect(nested, found);
            continue;
        }
        // Some sites give an id as the `url`.
        let links = [node.url, node.webpage_url];
        let mut links = links.iter().flatten();
        if let Some(url) = links.find_map(|link| routing::parse_link(link)) {
            found.push(Entry {
                url: url.into(),
                title: name(node.title),
                duration: node.duration,
            });
        }
    }
}

fn parse(json: &[u8]) -> serde_json::Result<Playlist> {
    let node: Node = serde_json::from_slice(json)?;
    let mut entries = Vec::new();
    collect(node.entries.unwrap_or_default(), &mut entries);
    let more = entries.len() > LIMIT;
    entries.truncate(LIMIT);
    Ok(Playlist {
        title: name(node.title),
        entries,
        more,
    })
}

impl Queue {
    /// Lists a playlist without downloading it. Dropping the future stops
    /// yt-dlp. A link yt-dlp does not know is not a playlist: gallery-dl may
    /// still download it.
    pub async fn read_playlist(&self, link: &Url) -> Result<Playlist, String> {
        let id = format!("playlist-{}", uuid::Uuid::new_v4());
        let cookie = self
            .write_cookie(&id)
            .await
            .map_err(|e| format!("one-dl could not use the cookie: {e}"))?;
        let file = cookie.as_ref().map(|c| c.path().display().to_string());
        let run = self
            .tools
            .command(Engine::YtDlp)
            .args(args(link.as_str(), file.as_deref()))
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(TIMEOUT, run)
            .await
            .map_err(|_| "The site took too long to list the videos. Try again.".to_string())?
            .map_err(|e| format!("one-dl could not start yt-dlp: {e}"))?;
        let list = parse(&output.stdout);
        // One broken tab of a channel is an error too, next to the videos of
        // the others.
        let found = matches!(&list, Ok(list) if !list.entries.is_empty());
        if !output.status.success() && !found {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return match engine::classify(&stderr) {
                Failure::Unsupported => Ok(Playlist {
                    title: None,
                    entries: Vec::new(),
                    more: false,
                }),
                Failure::Login => Err(LOGIN.into()),
                Failure::Format | Failure::Other => Err(engine::error_message(&stderr)),
            };
        }
        list.map_err(|error| {
            tracing::warn!(%error, "[developer] Could not read the playlist yt-dlp printed");
            "one-dl could not read the list of videos.".to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::tests::fake_queue;

    #[test]
    fn the_link_comes_last_after_a_double_dash() {
        let args = args("https://x/--exec", Some("/c"));
        assert_eq!(
            args[args.len() - 4..],
            ["--cookies", "/c", "--", "https://x/--exec"]
        );
        assert!(args.contains(&"1:501".to_string()));
    }

    #[test]
    fn the_tabs_of_a_channel_become_one_list() {
        let list = parse(
            br#"{"_type":"playlist","title":"Lakes","entries":[
                {"title":"Videos","webpage_url":"https://x/videos","entries":[
                    {"title":"One","url":"https://x/1","duration":61.5}, null]},
                {"title":"Two","url":"2","webpage_url":"https://x/2"},
                {"title":" ","url":"https://x/3"},
                {"title":"Broken","url":"file:///etc/passwd"}]}"#,
        )
        .expect("list");
        let entry = |n: u8, title: Option<&str>, duration| Entry {
            url: format!("https://x/{n}"),
            title: title.map(String::from),
            duration,
        };
        assert_eq!(
            list,
            Playlist {
                title: Some("Lakes".into()),
                entries: vec![
                    entry(1, Some("One"), Some(61.5)),
                    entry(2, Some("Two"), None),
                    entry(3, None, None)
                ],
                more: false
            }
        );
    }

    #[test]
    fn a_long_list_is_cut_and_says_so() {
        let list = |count: usize| {
            let entries: Vec<_> = (0..count)
                .map(|n| serde_json::json!({"url": format!("https://x/{n}")}))
                .collect();
            parse(&serde_json::to_vec(&serde_json::json!({ "entries": entries })).expect("json"))
                .expect("list")
        };
        assert!(!list(LIMIT).more);
        let cut = list(LIMIT + 1);
        assert_eq!((cut.entries.len(), cut.more), (LIMIT, true));
    }

    #[tokio::test]
    async fn reads_a_playlist_with_the_cookies_and_deletes_their_file() {
        let root = tempfile::tempdir().expect("dir");
        let queue = fake_queue(root.path());
        crate::db::set_cookies(
            &mut queue.db(),
            &[("x.com".to_string(), "a cookie\n".to_string())].into(),
        )
        .expect("cookie");
        let read = |url: &str| {
            let link = routing::parse_link(url).expect("link");
            let queue = queue.clone();
            async move { queue.read_playlist(&link).await }
        };
        let list = read("https://ex.ample/playlist").await.expect("list");
        assert_eq!(list.title.as_deref(), Some("a cookie"));
        assert_eq!(list.entries.len(), 1);
        // One tab of this channel fails, and yt-dlp with it.
        let channel = read("https://ex.ample/channel").await.expect("list");
        assert_eq!(channel.entries.len(), 1);
        // Images are for gallery-dl, which the queue tries by itself.
        let image = read("https://ex.ample/image").await.expect("image");
        assert!(image.entries.is_empty());
        let login = read("https://ex.ample/login").await;
        assert_eq!(login, Err(LOGIN.into()));
        let left = std::fs::read_dir(queue.config.data_dir.join("work")).expect("work");
        assert_eq!(left.count(), 0, "no cookie file is left");
    }
}
