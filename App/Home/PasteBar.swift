import SwiftUI

/// The link field above the tab bar, within thumb reach.
struct PasteBar: View {
    @Binding var text: String
    let onSubmit: (URL) -> Void
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var added = 0
    @State private var refused = 0

    private var link: URL? { DownloadLink.parse(text) }

    var body: some View {
        // At accessibility sizes the button moves under the field, so the field keeps room for the link.
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .trailing, spacing: 8))
                                                  : AnyLayout(HStackLayout(spacing: 8))
        VStack(alignment: .leading, spacing: 4) {
            if !text.isEmpty && link == nil {
                Text("A link starts with https://")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .padding(.top, 6)
            }
            layout {
                Label {
                    TextField("Paste a link", text: $text)
                        .keyboardType(.URL)
                        .textContentType(.URL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.go)
                        .onSubmit(submit)
                        .accessibilityIdentifier("linkField")
                } icon: {
                    Image(systemName: "link").foregroundStyle(.secondary)
                }
                Button("Get", systemImage: "arrow.down", action: submit)
                    .buttonStyle(.glassProminent)
                    .disabled(link == nil)
                    .accessibilityIdentifier("getButton")
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, 6)
        .padding(.vertical, 6)
        .frame(minHeight: 52)
        .glassEffect(in: .rect(cornerRadius: 26))
        .padding(.horizontal)
        .padding(.bottom, 8)
        .sensoryFeedback(.tap, trigger: added)
        .sensoryFeedback(.error, trigger: refused)
    }

    private func submit() {
        guard let link else {
            refused += 1
            return
        }
        onSubmit(link)
        added += 1
        text = ""
    }
}
