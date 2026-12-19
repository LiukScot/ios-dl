//! The command lines of yt-dlp and gallery-dl, and what their output means.
//! Everything here is pure, so the contract with each program is tested
//! without running it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::choices::{Choices, Tags};
use crate::routing::{parse_link, wants_browser, Engine};

/// The line yt-dlp prints for each progress step (`--progress-template`).
const PROGRESS_TAG: &str = "[one-dl-progress]";
/// The line yt-dlp prints once the media is known, before the transfer.
const INFO_TAG: &str = "[one-dl-info]";

/// The arguments for one run. The link always comes last, after `--`, so a
/// link can never be read as an option.
pub fn args(
    engine: Engine,
    link: &str,
    choices: &Choices,
    tags: Tags,
    work_dir: &Path,
    cookie_file: Option<&Path>,
) -> Vec<String> {
    let dir = work_dir.display().to_string();
    let mut args: Vec<String> = match engine {
        Engine::YtDlp => vec![
            "--newline".into(),
            // `--print` makes yt-dlp quiet, which also hides the progress lines.
            "--progress".into(),
            "--no-simulate".into(),
            "--no-playlist".into(),
            "--no-colors".into(),
            "--print".into(),
            format!("before_dl:{INFO_TAG}%(.{{title,ext,extractor_key,vcodec,acodec}})j"),
            "--progress-template".into(),
            format!(
                "download:{PROGRESS_TAG}%(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.speed)s %(progress.eta)s"
            ),
            "--write-thumbnail".into(),
            "--convert-thumbnails".into(),
            "jpg".into(),
            "--paths".into(),
            dir,
            "--output".into(),
            "%(title).150B [%(id)s].%(ext)s".into(),
            "--output".into(),
            "thumbnail:one-dl-thumbnail.%(ext)s".into(),
        ],
        Engine::GalleryDl => vec!["--directory".into(), dir],
    };
    if engine == Engine::YtDlp {
        args.extend(choices.args(tags));
    }
    if parse_link(link).is_some_and(|url| wants_browser(&url)) {
        args.extend(match engine {
            Engine::YtDlp => ["--impersonate".into(), "chrome".into()],
            Engine::GalleryDl => ["--option".into(), "browser=chrome".into()],
        });
    }
    if let Some(file) = cookie_file {
        args.push("--cookies".into());
        args.push(file.display().to_string());
    }
    args.push("--".into());
    args.push(link.into());
    args
}

/// One progress step of yt-dlp. Fields yt-dlp does not know are `None`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Progress {
    pub received: u64,
    pub total: Option<u64>,
    pub speed: Option<u64>,
    pub eta: Option<u64>,
}

fn number(field: &str) -> Option<u64> {
    let value: f64 = field.parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value as u64)
}

pub fn parse_progress(line: &str) -> Option<Progress> {
    let rest = line.strip_prefix(PROGRESS_TAG)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let [received, total, estimate, speed, eta] = fields[..] else {
        return None;
    };
    Some(Progress {
        received: number(received)?,
        total: number(total).or_else(|| number(estimate)),
        speed: number(speed),
        eta: number(eta),
    })
}

/// What yt-dlp says about the media before downloading it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Info {
    pub title: Option<String>,
    pub ext: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
}

impl Info {
    /// `video`, `audio` or `image`, from the codecs and the extension.
    pub fn kind(&self) -> &'static str {
        let has = |codec: &Option<String>| codec.as_deref().is_some_and(|c| c != "none");
        let image_ext = matches!(
            self.ext.as_deref(),
            Some("gif" | "jpg" | "jpeg" | "png" | "webp")
        );
        if image_ext {
            "image"
        } else if has(&self.vcodec) {
            "video"
        } else if has(&self.acodec) {
            "audio"
        } else {
            "video"
        }
    }
}

pub fn parse_info(line: &str) -> Option<Info> {
    serde_json::from_str(line.strip_prefix(INFO_TAG)?).ok()
}

/// gallery-dl prints the path of each file it saved, one per line; a file it
/// already had starts with `# `.
pub fn is_saved_file(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.starts_with('#') && Path::new(line).is_absolute()
}

/// Why a run failed, as the interface explains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The site wants a login: the fix is a cookie.
    Login,
    /// The engine does not handle this link: try the other engine.
    Unsupported,
    /// The file cannot be turned into the chosen format: the fix is another
    /// choice.
    Format,
    /// Private, removed, or never there.
    Unavailable,
    /// The site does not send it to the country of the server.
    Country,
    /// The site stopped answering a server that asked too much: the fix is to
    /// wait.
    TooMany,
    /// The site did not answer.
    Network,
    /// The disk of the server is full.
    Disk,
    Other,
}

impl Failure {
    pub fn as_str(self) -> &'static str {
        match self {
            Failure::Login => "login",
            Failure::Unsupported => "unsupported",
            Failure::Format => "format",
            Failure::Unavailable => "unavailable",
            Failure::Country => "country",
            Failure::TooMany => "too_many",
            Failure::Network => "network",
            Failure::Disk => "disk",
            Failure::Other => "other",
        }
    }
}

pub fn classify(stderr: &str) -> Failure {
    let text = stderr.to_ascii_lowercase();
    const LOGIN: [&str; 9] = [
        "account authentication is required",
        "login required",
        "sign in to confirm",
        "use --cookies",
        "authorizationerror",
        "authrequired",
        "401 unauthorized",
        // What the two say of a Reddit session that expired, or of none.
        "unable to access the reddit api",
        "blocked by network security",
    ];
    const UNSUPPORTED: [&str; 4] = [
        "unsupported url",
        "no video formats found",
        "there's no video",
        "no suitable extractor",
    ];
    const DISK: &str = "no space left on device";
    const COUNTRY: [&str; 8] = [
        "in your country",
        "in your region",
        "from your location",
        "geo restrict",
        "geo-restrict",
        "geo-block",
        "georestrict",
        "451 unavailable",
    ];
    const TOO_MANY: [&str; 4] = [
        "http error 429",
        "429 too many requests",
        "rate-limited",
        "rate limit",
    ];
    const UNAVAILABLE: [&str; 12] = [
        "private video",
        "video is private",
        "video unavailable",
        "video is not available",
        "video is unavailable",
        "no longer available",
        "has been removed",
        "http error 404",
        "http error 410",
        "404 not found",
        "410 gone",
        "notfounderror",
    ];
    const NETWORK: [&str; 9] = [
        "failed to resolve",
        "name or service not known",
        "name resolution",
        "network is unreachable",
        "no route to host",
        "connection refused",
        "connection reset",
        "timed out",
        "failed to establish a new connection",
    ];
    // A warning names a problem the program got past.
    let errors = text
        .lines()
        .filter(|line| line.contains("error") && !line.contains("warning"))
        .collect::<Vec<_>>()
        .join("\n");
    let says = |needles: &[&str]| needles.iter().any(|needle| errors.contains(needle));
    if LOGIN.iter().any(|needle| text.contains(needle)) {
        Failure::Login
    } else if UNSUPPORTED.iter().any(|needle| text.contains(needle)) {
        Failure::Unsupported
    } else if text.contains(DISK) {
        Failure::Disk
    } else if says(&COUNTRY) {
        Failure::Country
    } else if says(&TOO_MANY) {
        Failure::TooMany
    } else if says(&UNAVAILABLE) {
        Failure::Unavailable
    } else if says(&NETWORK) {
        Failure::Network
    } else if text.contains("postprocessing: ") || text.contains("thumbnail embedding") {
        // With `--ignore-errors` the first prefix is missing.
        Failure::Format
    } else {
        Failure::Other
    }
}

/// The last error line, without the program's prefix, to show to the user.
pub fn error_message(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.to_ascii_lowercase().contains("error"))
        .or_else(|| {
            stderr
                .lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
        })
        .unwrap_or("The program stopped without saying why.");
    let line = line.strip_prefix("ERROR:").unwrap_or(line).trim();
    line.chars().take(300).collect()
}

/// The shortest cookie value hidden wherever it appears. Shorter ones are
/// settings such as `1`, `true` or `en`, found in every log.
const SECRET_LENGTH: usize = 6;

/// What a program wrote, without the links and the values of `cookies`, the
/// stored `cookies.txt` lines.
pub fn redact(text: &str, cookies: &str) -> String {
    let mut values: Vec<&str> = cookies
        .lines()
        .filter_map(|line| line.split('\t').nth(6))
        .filter(|value| value.len() >= SECRET_LENGTH)
        .collect();
    // A value can hold a shorter one.
    values.sort_by_key(|value| std::cmp::Reverse(value.len()));
    let mut clean = hide_links(text);
    for value in values {
        clean = clean.replace(value, "[cookie]");
    }
    clean
}

fn hide_links(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = [rest.find("://"), rest.find("magnet:")]
        .into_iter()
        .flatten()
        .min()
    {
        let scheme = rest[..at]
            .trim_end_matches(|c: char| c.is_ascii_alphanumeric())
            .len();
        clean.push_str(&rest[..scheme]);
        clean.push_str("[link]");
        let end = rest[at..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`'))
            .map_or(rest.len(), |length| at + length);
        rest = &rest[end..];
    }
    clean.push_str(rest);
    clean
}

/// The site a `cookies.txt` line belongs to: its domain field without the
/// `#HttpOnly_` marker, the leading dot and `www.`.
fn cookie_site(domain: &str) -> Option<String> {
    let domain = domain.strip_prefix("#HttpOnly_").unwrap_or(domain);
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let domain = domain.strip_prefix("www.").unwrap_or(&domain).to_string();
    let valid = domain.contains('.')
        && domain.len() <= 253
        && domain.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    valid.then_some(domain)
}

/// Splits a Netscape `cookies.txt` file, as browser extensions export it,
/// into its cookie lines grouped by site. Comments and malformed lines are
/// dropped; an empty map means the file holds no cookie.
pub fn parse_cookies_txt(text: &str) -> BTreeMap<String, String> {
    let mut sites: BTreeMap<String, String> = BTreeMap::new();
    for line in text.lines().map(|line| line.trim_end_matches('\r')) {
        if line.starts_with('#') && !line.starts_with("#HttpOnly_") {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 7 || fields[5].is_empty() {
            continue;
        }
        if let Some(site) = cookie_site(fields[0]) {
            let lines = sites.entry(site).or_default();
            lines.push_str(line);
            lines.push('\n');
        }
    }
    sites
}

/// The file passed with `--cookies`: the header both programs expect, then
/// the stored lines.
pub fn cookie_file(lines: &str) -> String {
    format!("# Netscape HTTP Cookie File\n{lines}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_comes_last_after_a_double_dash() {
        for engine in [Engine::YtDlp, Engine::GalleryDl] {
            let args = args(
                engine,
                "--exec=rm",
                &Choices::default(),
                Tags::All,
                Path::new("/w"),
                Some(Path::new("/c.txt")),
            );
            let n = args.len();
            assert_eq!(args[n - 2..], ["--".to_string(), "--exec=rm".to_string()]);
            let at = args
                .iter()
                .position(|a| a == "--cookies")
                .expect("cookie option");
            assert_eq!(args[at + 1], "/c.txt");
        }
    }

    #[test]
    fn yt_dlp_shows_progress_although_print_makes_it_quiet() {
        let args = args(
            Engine::YtDlp,
            "https://x",
            &Choices::default(),
            Tags::All,
            Path::new("/w"),
            None,
        );
        assert!(args.contains(&"--print".to_string()));
        assert!(args.contains(&"--progress".to_string()));
    }

    #[test]
    fn no_cookie_option_without_a_cookie() {
        let args = |engine| {
            let choices = Choices::default();
            args(
                engine,
                "https://x",
                &choices,
                Tags::All,
                Path::new("/w"),
                None,
            )
        };
        assert!(!args(Engine::YtDlp).contains(&"--cookies".to_string()));
        assert_eq!(
            args(Engine::GalleryDl),
            ["--directory", "/w", "--", "https://x"],
            "the choices are yt-dlp's alone"
        );
    }

    #[test]
    fn progress_reads_numbers_and_unknowns() {
        let line = "[one-dl-progress]1048576 NA 4194304.5 2097152.0 3";
        assert_eq!(
            parse_progress(line),
            Some(Progress {
                received: 1_048_576,
                total: Some(4_194_304),
                speed: Some(2_097_152),
                eta: Some(3)
            })
        );
        assert_eq!(
            parse_progress("[one-dl-progress]10 NA NA NA NA"),
            Some(Progress {
                received: 10,
                total: None,
                speed: None,
                eta: None
            })
        );
        assert_eq!(parse_progress("[download] 10%"), None);
        assert_eq!(parse_progress("[one-dl-progress]1 2"), None);
    }

    #[test]
    fn info_gives_title_and_kind() {
        let info = parse_info(
            r#"[one-dl-info]{"title":"Lake","ext":"mp4","vcodec":"avc1","acodec":"mp4a"}"#,
        )
        .expect("info");
        assert_eq!(info.title.as_deref(), Some("Lake"));
        assert_eq!(info.kind(), "video");
        let audio = parse_info(
            r#"[one-dl-info]{"title":"Beats","ext":"m4a","vcodec":"none","acodec":"mp4a"}"#,
        )
        .expect("info");
        assert_eq!(audio.kind(), "audio");
        let gif = parse_info(r#"[one-dl-info]{"title":"Cat","ext":"gif"}"#).expect("info");
        assert_eq!(gif.kind(), "image");
        assert!(parse_info("[one-dl-info]not json").is_none());
    }

    #[test]
    fn gallery_dl_saved_files_are_absolute_paths() {
        assert!(is_saved_file("/work/abc/1.jpg\n"));
        assert!(!is_saved_file("# /work/abc/1.jpg"));
        assert!(!is_saved_file("[reddit][info] something"));
        assert!(!is_saved_file(""));
    }

    #[test]
    fn reddit_sees_a_browser_and_other_sites_do_not() {
        let args = |engine, link| {
            let choices = Choices::default();
            args(engine, link, &choices, Tags::All, Path::new("/w"), None).join(" ")
        };
        for link in [
            "https://www.reddit.com/r/a/comments/1/b/",
            "https://v.redd.it/1",
        ] {
            let line = args(Engine::YtDlp, link);
            assert!(line.contains(" --impersonate chrome -- "), "{line}");
        }
        assert_eq!(
            args(Engine::GalleryDl, "https://i.redd.it/1.jpg"),
            "--directory /w --option browser=chrome -- https://i.redd.it/1.jpg"
        );
        assert!(!args(Engine::YtDlp, "https://notreddit.com/1").contains("--impersonate"));
    }

    #[test]
    fn failures_are_told_apart() {
        for stderr in [
            "ERROR: [Reddit] abc: Your IP address is unable to access the Reddit API",
            "[reddit][error] \"You've been blocked by network security.\"",
        ] {
            assert_eq!(classify(stderr), Failure::Login, "{stderr}");
        }
        assert_eq!(
            classify("ERROR: [Reddit] abc: Account authentication is required."),
            Failure::Login
        );
        assert_eq!(
            classify("ERROR: [youtube] x: Sign in to confirm you're not a bot. Use --cookies"),
            Failure::Login
        );
        assert_eq!(
            classify("[reddit][error] AuthorizationError: 401"),
            Failure::Login
        );
        assert_eq!(
            classify("ERROR: Unsupported URL: https://i.redd.it/a.gif"),
            Failure::Unsupported
        );
        assert_eq!(
            classify("ERROR: Postprocessing: Conversion failed!"),
            Failure::Format
        );
        assert_eq!(
            classify("ERROR: Supported filetypes for thumbnail embedding are: mp3, mkv/mka"),
            Failure::Format
        );
        assert_eq!(
            classify("ERROR: [youtube] a: Requested format is not available. Use --list-formats"),
            Failure::Other,
            "the site sent no video at all: another choice does not help"
        );
        assert_eq!(
            classify("ERROR: unable to download: HTTP Error 500"),
            Failure::Other
        );
    }

    #[test]
    fn each_error_with_its_own_remedy_is_recognised() {
        for (stderr, expected) in [
            ("ERROR: [youtube] x: Private video. Sign in if you've been granted access to this video", Failure::Unavailable),
            ("ERROR: [youtube] x: Video unavailable. This video has been removed by the uploader", Failure::Unavailable),
            ("[imgur][error] NotFoundError: Requested gallery could not be found", Failure::Unavailable),
            ("ERROR: [youtube] x: Video unavailable. The uploader has not made this video available in your country", Failure::Country),
            ("ERROR: [generic] This video is not available from your location due to geo restriction", Failure::Country),
            ("ERROR: [youtube] x: Video unavailable. This content isn't available, try again later. The current session has been rate-limited by YouTube", Failure::TooMany),
            ("[x][error] HttpError: '429 Too Many Requests' for 'https://x'", Failure::TooMany),
            ("ERROR: [generic] Unable to download webpage: [Errno -2] Name or service not known", Failure::Network),
            ("ERROR: unable to download video data: The read operation timed out", Failure::Network),
            ("ERROR: Postprocessing: Error opening output: No space left on device", Failure::Disk),
            ("ERROR: unable to write data: [Errno 28] No space left on device", Failure::Disk),
        ] {
            assert_eq!(classify(stderr), expected, "{stderr}");
        }
    }

    #[test]
    fn a_warning_does_not_name_the_failure() {
        let stderr = "WARNING: [youtube] HTTP Error 429: Too Many Requests. Retrying (1/3)...\n\
                      ERROR: Postprocessing: Conversion failed!";
        assert_eq!(classify(stderr), Failure::Format);
    }

    #[test]
    fn the_log_hides_links_and_cookies() {
        let cookies = ".x.com\tTRUE\t/\tTRUE\t0\tsession\ts3cret-value\n\
                       .x.com\tTRUE\t/\tTRUE\t0\tlang\ten\n\
                       .x.com\tTRUE\t/\tTRUE\t0\tlong\ts3cret-value-2\n";
        let text = "[x][error] 'https://x.com/a?token=1' for s3cret-value-2\n\
                    sent s3cret-value (see http://y.it/è), then magnet:?xt=urn:btih:aa";
        assert_eq!(
            redact(text, cookies),
            "[x][error] '[link]' for [cookie]\nsent [cookie] (see [link] then [link]"
        );
        assert_eq!(redact("no link: 3/4 in en", cookies), "no link: 3/4 in en");
    }

    #[test]
    fn error_message_is_the_last_error_line() {
        let stderr = "[info] start\nERROR: Unsupported URL: https://x\nwarning tail\n";
        assert_eq!(error_message(stderr), "Unsupported URL: https://x");
        assert_eq!(error_message("only a line"), "only a line");
        assert_eq!(error_message(""), "The program stopped without saying why.");
        assert_eq!(
            error_message(&format!("ERROR: {}", "x".repeat(400))).len(),
            300
        );
    }

    #[test]
    fn cookies_txt_is_grouped_by_site() {
        let text = "# Netscape HTTP Cookie File\r\n\
# a comment\n\
.reddit.com\tTRUE\t/\tTRUE\t0\treddit_session\tabc\n\
#HttpOnly_www.reddit.com\tFALSE\t/\tTRUE\t0\ttoken\tdef\n\
.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tghi\n\
broken line\n\
.x.com\tTRUE\t/\tTRUE\t0\t\tno-name\n";
        let sites = parse_cookies_txt(text);
        assert_eq!(
            sites.keys().collect::<Vec<_>>(),
            ["reddit.com", "youtube.com"]
        );
        assert_eq!(
            sites["reddit.com"],
            ".reddit.com\tTRUE\t/\tTRUE\t0\treddit_session\tabc\n#HttpOnly_www.reddit.com\tFALSE\t/\tTRUE\t0\ttoken\tdef\n"
        );
        assert!(parse_cookies_txt("name=value").is_empty());
        assert_eq!(cookie_file("a\n"), "# Netscape HTTP Cookie File\na\n");
    }
}
