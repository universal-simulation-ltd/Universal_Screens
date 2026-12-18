import SwiftUI
import UIKit

/// App entry point. Mirrors the Android app's structure: a connect screen, then
/// the clicker. Viewer / full-control (video) modes are stubbed for now.
@main
struct ScreenExtenderApp: App {
    /// Light unless the user picks otherwise under Advanced ▸ Appearance — see
    /// `Appearance` in Theme.swift for why the default is not "follow the system".
    @AppStorage(Appearance.storageKey) private var appearance: Appearance = .light
    /// The UNI·SIM Hub theme colour is re-read whenever the app comes to the
    /// front, which is when a change made in the Hub can have happened.
    @Environment(\.scenePhase) private var scenePhase
    /// The welcome card, once to everyone (WelcomeCard below).
    @AppStorage(WelcomeCard.seenKey) private var welcomeSeen = false

    var body: some Scene {
        WindowGroup {
            ContentView()
                .overlay {
                    if !welcomeSeen {
                        WelcomeCard { withAnimation(.easeOut(duration: 0.2)) { welcomeSeen = true } }
                            .transition(.opacity)
                    }
                }
                .tint(Color.brandFill)
                .preferredColorScheme(appearance.colorScheme)
                .onChange(of: scenePhase, initial: true) { _, phase in
                    if phase == .active { SuiteTheme.shared.refresh() }
                }
                // ⚠️ Belt and braces for "Match my device". Going from an explicit
                // scheme back to `.preferredColorScheme(nil)` has not always
                // released the window in SwiftUI — it could stay on the last
                // explicit scheme until relaunch. Setting the window's override
                // directly (which is what the modifier does underneath) makes
                // `.unspecified` stick, and sheets inherit it from the window.
                .onChange(of: appearance, initial: true) { _, chosen in
                    applyInterfaceStyle(chosen.interfaceStyle)
                }
        }
    }

    private func applyInterfaceStyle(_ style: UIUserInterfaceStyle) {
        for scene in UIApplication.shared.connectedScenes {
            guard let windowScene = scene as? UIWindowScene else { continue }
            for window in windowScene.windows { window.overrideUserInterfaceStyle = style }
        }
    }
}

/// The suite's welcome card (SDK `<WelcomeCard>`, 2026-12-18), drawn natively:
/// a centred card over a dimmed screen, the app's icon, "Welcome to Universal
/// Screens" and one paragraph on what it does. Shown ONCE TO EVERYONE, people
/// who had the app before included (James: "show it to people even if they
/// already have the app"). A tap anywhere, or the ✕, closes it for good;
/// Tune ▸ Reset to defaults brings it back.
///
/// ⓘ No language line, unlike the other apps' cards: Screens' own screens are
/// English-only, and Tune's Language switches only the knowledge base, so a
/// language on the welcome would promise more than it does. Add one when the
/// app itself is translated. Android: `WelcomeCard.kt`.
struct WelcomeCard: View {
    static let seenKey = "screens.welcomeSeen"
    let onClose: () -> Void
    private var theme: SuiteTheme { SuiteTheme.shared }

    var body: some View {
        ZStack {
            Color.black.opacity(0.55).ignoresSafeArea()
            VStack(spacing: 16) {
                Image(theme.logoName)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 72, height: 72)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .accessibilityHidden(true)
                Text("Welcome to Universal Screens")
                    .font(.title2.weight(.bold))
                    .multilineTextAlignment(.center)
                    .accessibilityAddTraits(.isHeader)
                Text("Use your phone as a clicker, trackpad, remote control, mirror or second screen for your computer. Put Universal Screens on the computer too, then connect over the same Wi-Fi.")
                    .font(.body)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                // The Universal Apps' sign-off (James, 2026-12-18), as SDK WelcomeCard `signOff`.
                Text("All free of charge. All free of ads.\nLove, UNI·SIM")
                    .font(.body)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                Text("Tap anywhere to start")
                    .font(.subheadline.weight(.semibold))
                    .opacity(0.85)
                    .padding(.top, 4)
            }
            .foregroundStyle(.white)
            .padding(.horizontal, 24)
            .padding(.top, 32)
            .padding(.bottom, 24)
            .frame(maxWidth: 360)
            .background(
                LinearGradient(colors: [Color(red: 124 / 255, green: 45 / 255, blue: 18 / 255),
                                        Color(red: 194 / 255, green: 65 / 255, blue: 12 / 255)],
                               startPoint: .topLeading, endPoint: .bottomTrailing),
                in: RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(alignment: .topTrailing) {
                Button(action: onClose) {
                    Image(systemName: "xmark")
                        .font(.body.weight(.semibold))
                        .foregroundStyle(.white)
                        .frame(width: 44, height: 44)
                }
                .accessibilityLabel("Close the welcome")
            }
            .shadow(color: .black.opacity(0.3), radius: 24, y: 8)
            .padding(24)
        }
        .contentShape(Rectangle())
        .onTapGesture(perform: onClose)
        .accessibilityAddTraits(.isModal)
    }
}
