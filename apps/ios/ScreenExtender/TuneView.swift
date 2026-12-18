import SwiftUI

/// Tune this app (James, 2026-12-12: "the settings and knowledge base should be
/// in a tune this app page"), the suite's one place for an app's settings: this
/// iPhone's name, Appearance and Language, then Advanced ▸ Knowledge base /
/// About this app, and Reset to defaults. The home screen's Advanced keeps only
/// the manual ways to connect. The Android client's TuneApp.kt is the same page.
///
/// Settings save as they change; the cross (or a swipe down) closes the sheet.
struct TuneView: View {
    @Environment(\.dismiss) private var dismiss
    @AppStorage(Appearance.storageKey) private var appearance: Appearance = .light
    @AppStorage(Knowledge.languageKey) private var savedLanguage = ""
    @State private var deviceName = ConnectionStore.loadDeviceName()
    @State private var showAbout = false
    @State private var showKnowledge = false

    private var language: String { Knowledge.language(saved: savedLanguage) }
    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    var body: some View {
        let words = Knowledge.words(language)
        NavigationStack {
            Form {
                Section {
                    HStack(spacing: 12) {
                        tile(isPad ? "ipad" : "iphone")
                        TextField(UIDevice.current.name, text: $deviceName)
                            .autocorrectionDisabled()
                            .onChange(of: deviceName) { _, v in ConnectionStore.saveDeviceName(v) }
                    }
                } header: {
                    Text(isPad ? "This iPad" : "This iPhone")
                } footer: {
                    Text("The name of the screen this \(isPad ? "iPad" : "iPhone") adds on your computer.")
                }

                Section("Look") {
                    Picker(selection: $appearance) {
                        ForEach(Appearance.allCases) { choice in
                            Text(choice.label).tag(choice)
                        }
                    } label: {
                        row("Appearance", symbol: "circle.lefthalf.filled")
                    }
                    Picker(selection: Binding(get: { language }, set: { savedLanguage = $0 })) {
                        ForEach(Knowledge.languages, id: \.code) { lang in
                            Text(lang.name).tag(lang.code)
                        }
                    } label: {
                        row(words.language, symbol: "globe")
                    }
                }
                .pickerStyle(.menu)
                .tint(Color.brandOrange)

                // Advanced ▸ Knowledge base / About this app: the suite's menu shape.
                Section("Advanced") {
                    Button { showKnowledge = true } label: {
                        navRow(words.title, symbol: "book")
                    }
                    Button { showAbout = true } label: {
                        navRow("About this app", symbol: "info.circle")
                    }
                }

                Section {
                    Button {
                        ConnectionStore.saveDeviceName("")
                        deviceName = ""
                        appearance = .light
                        savedLanguage = ""
                        // The welcome card shows again.
                        UserDefaults.standard.removeObject(forKey: WelcomeCard.seenKey)
                    } label: {
                        row("Reset to defaults", symbol: "arrow.counterclockwise")
                    }
                } footer: {
                    Text("This \(isPad ? "iPad" : "iPhone")'s name, Appearance and Language. Saved computers stay.")
                }
            }
            .navigationTitle("Tune this app")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { dismiss() } label: {
                        Image(systemName: "xmark")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(.secondary)
                    }
                    .accessibilityLabel("Close")
                }
            }
        }
        .sheet(isPresented: $showAbout) { AboutView() }
        .sheet(isPresented: $showKnowledge) { KnowledgeView() }
    }

    /// The orange-tinted square holding a row's symbol, as on the home screen's cards.
    private func tile(_ symbol: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 15, weight: .medium))
            .foregroundStyle(Color.brandOrange)
            .frame(width: 30, height: 30)
            .background(Color.brandOrange.opacity(0.12), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
    }

    private func row(_ title: String, symbol: String) -> some View {
        HStack(spacing: 12) {
            tile(symbol)
            Text(title).foregroundStyle(Color.primary)
        }
    }

    private func navRow(_ title: String, symbol: String) -> some View {
        HStack(spacing: 12) {
            tile(symbol)
            Text(title).foregroundStyle(Color.primary)
            Spacer()
            Image(systemName: "chevron.right")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.tertiary)
        }
    }
}
