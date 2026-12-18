import Foundation
import Testing
@testable import ios_dl

struct DownloadLinkTests {
    @Test func acceptsWebLinksAndTrimsSpaces() throws {
        let url = try #require(DownloadLink.parse("  https://www.reddit.com/r/cats/comments/abc/snow/\n"))
        #expect(url.absoluteString == "https://www.reddit.com/r/cats/comments/abc/snow/")
        #expect(DownloadLink.parse("http://example.com") != nil)
    }

    @Test(arguments: ["", "ciao", "example.com/video", "ftp://example.com/a.mp4", "javascript:alert(1)",
                      "file:///etc/passwd", "https://", "https://example.com --exec rm"])
    func rejectsAnythingThatIsNotOneWebLink(_ text: String) {
        #expect(DownloadLink.parse(text) == nil)
    }

    @Test(arguments: [
        ("https://www.youtube.com/watch?v=x", "YouTube"),
        ("https://m.youtube.com/watch?v=x", "YouTube"),
        ("https://youtu.be/x", "YouTube"),
        ("https://old.reddit.com/r/a", "Reddit"),
        ("https://i.redd.it/a.gif", "Reddit"),
        ("https://notyoutube.com/a", "notyoutube.com"),
        ("https://www.example.org/a", "example.org"),
    ])
    func namesTheSite(_ link: String, _ expected: String) throws {
        let url = try #require(URL(string: link))
        #expect(DownloadLink.siteName(for: url) == expected)
    }

    @Test func placeholderTitleIsHostPathAndQuery() throws {
        let withQuery = try #require(URL(string: "https://www.example.com/video/42?t=3"))
        let root = try #require(URL(string: "https://example.com/"))
        let videoA = try #require(URL(string: "https://www.youtube.com/watch?v=a"))
        let videoB = try #require(URL(string: "https://www.youtube.com/watch?v=b"))

        #expect(DownloadLink.placeholderTitle(for: withQuery) == "example.com/video/42?t=3")
        #expect(DownloadLink.placeholderTitle(for: root) == "example.com")
        #expect(DownloadLink.placeholderTitle(for: videoA) != DownloadLink.placeholderTitle(for: videoB))
    }
}
