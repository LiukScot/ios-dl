import SwiftUI

struct HomeView: View {
    let queue: DownloadQueue
    @State private var linkText = ""

    var body: some View {
        NavigationStack {
            List {
                section("In progress", queue.inProgress)
                section("Queued", queue.waiting)
                section("Saved today", queue.saved(on: .now))
            }
            .listStyle(.insetGrouped)
            .scrollDismissesKeyboard(.interactively)
            .overlay {
                if queue.items.isEmpty {
                    ContentUnavailableView("Nothing to download", systemImage: "arrow.down.circle",
                                           description: Text("Paste or share a link to start."))
                }
            }
            .navigationTitle("Download")
            .safeAreaInset(edge: .bottom) {
                PasteBar(text: $linkText) { queue.add($0) }
            }
        }
    }

    @ViewBuilder
    private func section(_ title: LocalizedStringKey, _ items: [Download]) -> some View {
        if !items.isEmpty {
            Section(title) {
                ForEach(items) { item in
                    DownloadRow(item: item) { queue.togglePause(item.id) }
                }
            }
        }
    }
}
