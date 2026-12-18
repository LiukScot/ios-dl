import Foundation
import Testing
@testable import ios_dl

@MainActor
struct DownloadQueueTests {
    private let now = Date(timeIntervalSince1970: 1_800_000_000)
    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        return calendar
    }

    @Test func sortsItemsIntoSectionsKeepingTheirOrder() {
        let running = Download(title: "a", site: "s", kind: .video, state: .downloading(received: 1, total: 2, secondsLeft: 3))
        let paused = Download(title: "b", site: "s", kind: .video, state: .paused(received: 1, total: 2))
        let queued = Download(title: "c", site: "s", kind: .audio, state: .queued)
        let blocked = Download(title: "d", site: "s", kind: .video, state: .needsSignIn)
        let today = Download(title: "e", site: "s", kind: .image, state: .saved(at: now))
        let yesterday = Download(title: "f", site: "s", kind: .image, state: .saved(at: now.addingTimeInterval(-86_400)))
        let queue = DownloadQueue(items: [blocked, running, today, queued, paused, yesterday], calendar: calendar)

        #expect(queue.inProgress.map(\.title) == ["a", "b"])
        #expect(queue.waiting.map(\.title) == ["d", "c"])
        #expect(queue.saved(on: now).map(\.title) == ["e"])
    }

    @Test func addedLinkGoesAfterEveryExistingRow() throws {
        let queue = DownloadQueue(items: SampleQueue.items(now: now), calendar: calendar)
        let before = queue.waiting.map(\.id)

        queue.add(try #require(URL(string: "https://youtu.be/abc")))

        #expect(Array(queue.waiting.dropLast().map(\.id)) == before)
        let added = try #require(queue.waiting.last)
        #expect(added.state == .queued)
        #expect(added.kind == nil)
        #expect(added.site == "YouTube")
        #expect(added.title == "youtu.be/abc")
    }

    @Test func pauseAndResumeKeepTheBytesReceived() throws {
        let item = Download(title: "a", site: "s", kind: .video, state: .downloading(received: 5, total: 10, secondsLeft: 4))
        let queue = DownloadQueue(items: [item])

        queue.togglePause(item.id)
        #expect(queue.items[0].state == .paused(received: 5, total: 10))
        #expect(queue.items[0].progress == 0.5)

        queue.togglePause(item.id)
        guard case let .downloading(received, total, _) = queue.items[0].state else {
            Issue.record("Resume did not restart the download")
            return
        }
        #expect(received == 5 && total == 10)
    }

    @Test func pauseIgnoresItemsThatAreNotTransferring() {
        let item = Download(title: "a", site: "s", kind: .video, state: .queued)
        let queue = DownloadQueue(items: [item])
        queue.togglePause(item.id)
        #expect(queue.items[0].state == .queued)
        #expect(queue.items[0].progress == nil)
    }
}
