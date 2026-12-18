import Foundation

/// Made-up downloads that fill the Home until the app downloads for real.
enum SampleQueue {
    static func items(now: Date) -> [Download] {
        [
            Download(title: "Lake Como sunset timelapse", site: "YouTube", kind: .video, size: 22_900_000,
                     state: .downloading(received: 14_200_000, total: 22_900_000, secondsLeft: 8)),
            Download(title: "Lo-fi beats, 2-hour live mix", site: "YouTube", kind: .audio, size: 112_000_000, state: .queued),
            Download(title: "Cat discovers snow", site: "Reddit", kind: .gif, size: 3_400_000, state: .queued),
            Download(title: "Reel by @studiocucina", site: "Instagram", kind: .video, state: .needsSignIn),
            Download(title: "Carbonara in 60 seconds", site: "TikTok", kind: .image, size: 2_100_000,
                     state: .saved(at: now.addingTimeInterval(-1_800))),
        ]
    }
}
