import Foundation
import Observation

/// The downloads the Home shows, in the order they were added.
@MainActor @Observable
final class DownloadQueue {
    private(set) var items: [Download]
    private let calendar: Calendar

    init(items: [Download] = [], calendar: Calendar = .current) {
        self.items = items
        self.calendar = calendar
    }

    var inProgress: [Download] {
        items.filter {
            switch $0.state {
            case .downloading, .paused: true
            default: false
            }
        }
    }

    /// Waiting items, including those blocked on a sign-in, in the order they were added.
    var waiting: [Download] {
        items.filter { $0.state == .queued || $0.state == .needsSignIn }
    }

    func saved(on day: Date) -> [Download] {
        items.filter {
            if case let .saved(at) = $0.state { calendar.isDate(at, inSameDayAs: day) } else { false }
        }
    }

    /// Appends a queued download for `url` after every existing item, so rows already on screen do not move.
    func add(_ url: URL) {
        items.append(Download(
            title: DownloadLink.placeholderTitle(for: url),
            site: DownloadLink.siteName(for: url),
            kind: nil,
            state: .queued
        ))
    }

    /// Pauses a running download or resumes a paused one; other states are left as they are.
    func togglePause(_ id: Download.ID) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        switch items[index].state {
        case let .downloading(received, total, _):
            items[index].state = .paused(received: received, total: total)
        case let .paused(received, total):
            items[index].state = .downloading(received: received, total: total, secondsLeft: 0)
        default:
            break
        }
    }
}
