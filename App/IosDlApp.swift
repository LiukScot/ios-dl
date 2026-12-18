import SwiftUI

@main
struct IosDlApp: App {
    @State private var queue = DownloadQueue(items: SampleQueue.items(now: .now))
    @State private var tab = AppTab.download

    var body: some Scene {
        WindowGroup {
            TabView(selection: $tab) {
                Tab("Download", systemImage: "arrow.down.circle", value: AppTab.download) {
                    HomeView(queue: queue)
                }
                Tab("Library", systemImage: "square.grid.2x2", value: AppTab.library) {
                    NotYetView(title: "Library", systemImage: "square.grid.2x2")
                }
                Tab("History", systemImage: "clock", value: AppTab.history) {
                    NotYetView(title: "History", systemImage: "clock")
                }
                Tab("Settings", systemImage: "gearshape", value: AppTab.settings) {
                    NotYetView(title: "Settings", systemImage: "gearshape")
                }
            }
            .sensoryFeedback(.tap, trigger: tab)
        }
    }
}

private enum AppTab: Hashable {
    case download, library, history, settings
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
