import Foundation

enum MediaKind: Sendable {
    case video, audio, gif, image
}

enum DownloadState: Equatable, Sendable {
    case queued
    case downloading(received: Int64, total: Int64, secondsLeft: Int)
    case paused(received: Int64, total: Int64)
    /// The site refused the link until the user signs in.
    case needsSignIn
    case saved(at: Date)
}

struct Download: Identifiable, Equatable, Sendable {
    let id: UUID
    var title: String
    var site: String
    /// Nil until the site reports what the link points to.
    var kind: MediaKind?
    /// Expected file size in bytes, when the site reports it before the download starts.
    var size: Int64?
    var state: DownloadState

    init(id: UUID = UUID(), title: String, site: String, kind: MediaKind?, size: Int64? = nil, state: DownloadState) {
        self.id = id
        self.title = title
        self.site = site
        self.kind = kind
        self.size = size
        self.state = state
    }

    /// Fraction downloaded, from 0 to 1, or nil when no transfer has started.
    var progress: Double? {
        switch state {
        case let .downloading(received, total, _), let .paused(received, total):
            total > 0 ? min(1, Double(received) / Double(total)) : nil
        default:
            nil
        }
    }
}
