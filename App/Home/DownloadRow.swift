import SwiftUI

struct DownloadRow: View {
    let item: Download
    let onTogglePause: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: item.kind?.symbol ?? "link")
                .font(.title3)
                .foregroundStyle(.secondary)
                .frame(width: 44, height: 44)
                .background(Color(.tertiarySystemFill), in: .rect(cornerRadius: 8))
                .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 2) {
                Text(item.title)
                    .lineLimit(2)
                Text(details)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                if item.state == .needsSignIn {
                    Label {
                        Text("\(item.site) asks you to sign in.")
                    } icon: {
                        Image(systemName: "exclamationmark.circle.fill").foregroundStyle(.red)
                    }
                    .font(.subheadline)
                }
                if let progress = item.progress {
                    ProgressView(value: progress)
                        .padding(.top, 4)
                        .accessibilityLabel(Text("Progress"))
                }
            }

            if let isPaused {
                Spacer(minLength: 0)
                Button(isPaused ? LocalizedStringKey("Resume") : "Pause", systemImage: isPaused ? "play.fill" : "pause.fill",
                       action: onTogglePause)
                    .labelStyle(.iconOnly)
                    .buttonStyle(.bordered)
                    .buttonBorderShape(.circle)
                    .controlSize(.large)
            }
        }
        // Only a pause or a resume vibrates, not a download that starts or ends on its own.
        .sensoryFeedback(.tap, trigger: isPaused) { old, new in old != nil && new != nil }
    }

    /// Nil when the row has nothing to pause or resume.
    private var isPaused: Bool? {
        switch item.state {
        case .downloading: false
        case .paused: true
        default: nil
        }
    }

    private var details: String {
        var parts = [item.site]
        if let kind = item.kind { parts.append(kind.name) }
        switch item.state {
        case let .downloading(received, total, secondsLeft):
            parts.append(String(localized: "\(received.formatted(.byteCount(style: .file))) of \(total.formatted(.byteCount(style: .file)))"))
            if secondsLeft > 0 {
                let left = Duration.seconds(secondsLeft).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .narrow))
                parts.append(String(localized: "\(left) left"))
            }
        case let .paused(received, total):
            parts.append(String(localized: "Paused at \(received.formatted(.byteCount(style: .file))) of \(total.formatted(.byteCount(style: .file)))"))
        case let .saved(at):
            parts.append(at.formatted(date: .omitted, time: .shortened))
        case .queued, .needsSignIn:
            if let size = item.size { parts.append(size.formatted(.byteCount(style: .file))) }
        }
        return parts.joined(separator: " · ")
    }
}

private extension MediaKind {
    var symbol: String {
        switch self {
        case .video: "film"
        case .audio: "waveform"
        case .gif: "square.stack"
        case .image: "photo"
        }
    }

    var name: String {
        switch self {
        case .video: String(localized: "Video")
        case .audio: String(localized: "Audio")
        case .gif: String(localized: "GIF")
        case .image: String(localized: "Image")
        }
    }
}
