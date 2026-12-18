import SwiftUI

@main
struct IosDlApp: App {
    @State private var queue = DownloadQueue(items: SampleQueue.items(now: .now))

    var body: some Scene {
        WindowGroup {
            TabView {
                Tab("Download", systemImage: "arrow.down.circle") {
                    HomeView(queue: queue)
                }
                Tab("Library", systemImage: "square.grid.2x2") {
                    NotYetView(title: "Library", systemImage: "square.grid.2x2")
                }
                Tab("History", systemImage: "clock") {
                    NotYetView(title: "History", systemImage: "clock")
                }
                Tab("Settings", systemImage: "gearshape") {
                    NotYetView(title: "Settings", systemImage: "gearshape")
                }
            }
        }
    }
}

/// A tab whose screen is not built yet: it says so instead of showing an empty page.
private struct NotYetView: View {
    let title: LocalizedStringKey
    let systemImage: String

    var body: some View {
        NavigationStack {
            ContentUnavailableView(title, systemImage: systemImage,
                                   description: Text("Not available in this test build yet."))
                .navigationTitle(title)
        }
    }
}
