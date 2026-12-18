import Foundation

/// Reads a link the user pasted or shared. External input reaches the app only
/// through here, and only as a URL: it never carries downloader options.
enum DownloadLink {
    /// Returns the URL when `text` is a single http or https link with a host, else nil.
    /// Surrounding spaces and line breaks are ignored.
    static func parse(_ text: String) -> URL? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.contains(where: \.isWhitespace),
              let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(), scheme == "https" || scheme == "http",
              let host = url.host(), !host.isEmpty
        else { return nil }
        return url
    }

    private static let siteNames = [
        "youtube.com": "YouTube", "youtu.be": "YouTube",
        "reddit.com": "Reddit", "redd.it": "Reddit",
        "instagram.com": "Instagram",
        "tiktok.com": "TikTok",
        "x.com": "X", "twitter.com": "X",
    ]

    /// The site's brand name for known hosts, including their subdomains; otherwise the host without `www.`.
    static func siteName(for url: URL) -> String {
        let host = bareHost(of: url)
        for (domain, name) in siteNames where host == domain || host.hasSuffix("." + domain) {
            return name
        }
        return host
    }

    /// What the queue shows for a link before the site reports a title: host, path and query,
    /// without scheme or `www.`. The query stays because sites like YouTube name the video only there.
    static func placeholderTitle(for url: URL) -> String {
        let path = url.path()
        let query = url.query().map { "?" + $0 } ?? ""
        return bareHost(of: url) + (path == "/" ? "" : path) + query
    }

    private static func bareHost(of url: URL) -> String {
        let host = (url.host() ?? "").lowercased()
        return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
    }
}
