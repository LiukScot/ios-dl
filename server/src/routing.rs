use url::Url;

/// The program that downloads a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    YtDlp,
    GalleryDl,
}

impl Engine {
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::YtDlp => "yt-dlp",
            Engine::GalleryDl => "gallery-dl",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "yt-dlp" => Some(Engine::YtDlp),
            "gallery-dl" => Some(Engine::GalleryDl),
            _ => None,
        }
    }
}

/// Accepts only an absolute `http` or `https` link with a host, trimmed.
pub fn parse_link(text: &str) -> Option<Url> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let url = Url::parse(text).ok()?;
    let web = matches!(url.scheme(), "http" | "https");
    (web && url.host_str().is_some()).then_some(url)
}

/// The host without `www.`, which names the site and keys its cookies.
pub fn site(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

fn on_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// The engine that starts a link. yt-dlp saves no images, so Reddit's image
/// hosts and gallery posts go to gallery-dl (docs/sites/reddit.md); any other
/// link starts with yt-dlp and falls back to gallery-dl when it finds no video.
pub fn first_engine(url: &Url) -> Engine {
    let host = site(url);
    let path = url.path();
    let reddit_image = on_domain(&host, "i.redd.it") || on_domain(&host, "preview.redd.it");
    let reddit_gallery = on_domain(&host, "reddit.com") && path.starts_with("/gallery/");
    if reddit_image || reddit_gallery {
        Engine::GalleryDl
    } else {
        Engine::YtDlp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        parse_link(text).expect("valid link")
    }

    #[test]
    fn accepts_and_trims_web_links() {
        assert_eq!(
            url("  https://youtu.be/abc  ").as_str(),
            "https://youtu.be/abc"
        );
        assert!(parse_link("http://example.com/x?y=1").is_some());
    }

    #[test]
    fn refuses_what_is_not_a_web_link() {
        for text in [
            "",
            "ciao",
            "ftp://example.com/f",
            "file:///etc/passwd",
            "https://",
            "https://a.com/x y",
            "-o /tmp/x",
        ] {
            assert!(parse_link(text).is_none(), "{text}");
        }
    }

    #[test]
    fn site_drops_www_and_case() {
        assert_eq!(site(&url("https://WWW.Reddit.com/r/x")), "reddit.com");
        assert_eq!(site(&url("https://old.reddit.com/r/x")), "old.reddit.com");
    }

    #[test]
    fn reddit_images_and_galleries_go_to_gallery_dl() {
        assert_eq!(
            first_engine(&url("https://i.redd.it/abc.gif")),
            Engine::GalleryDl
        );
        assert_eq!(
            first_engine(&url("https://preview.redd.it/abc.png?w=1")),
            Engine::GalleryDl
        );
        assert_eq!(
            first_engine(&url("https://www.reddit.com/gallery/1abc")),
            Engine::GalleryDl
        );
    }

    #[test]
    fn everything_else_starts_with_yt_dlp() {
        for text in [
            "https://www.reddit.com/r/aww/comments/1abc/title/",
            "https://v.redd.it/abc",
            "https://www.youtube.com/watch?v=x",
            "https://notreddit.com/gallery/1",
        ] {
            assert_eq!(first_engine(&url(text)), Engine::YtDlp, "{text}");
        }
    }

    #[test]
    fn engine_names_round_trip() {
        for engine in [Engine::YtDlp, Engine::GalleryDl] {
            assert_eq!(Engine::parse(engine.as_str()), Some(engine));
        }
        assert_eq!(Engine::parse("aria2"), None);
    }
}
