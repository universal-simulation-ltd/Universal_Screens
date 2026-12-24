import SwiftUI

/// Shared brand styling + per-mode display metadata, so the home screen, mode
/// picker and connected headers all describe a mode the same way.

extension Color {
    /// The app's accent: UNI·SIM brand orange (#e05504), or the theme colour
    /// picked in UNI·SIM Hub when there is one (SuiteTheme.swift, 2026-12-11).
    /// A computed property, so every view that draws with it redraws when the
    /// choice changes. Text, icons and outlines; for anything with white on
    /// it use `brandFill`.
    static var brandOrange: Color { SuiteTheme.shared.accent ?? ownOrange }
    /// The accent as a fill with white on it (prominent buttons, the active
    /// stream control). The asset-catalog AccentColor is only the orange; the
    /// app root sets `.tint(Color.brandFill)` so the system controls follow.
    static var brandFill: Color { SuiteTheme.shared.fill ?? ownOrange }
    /// Screens' own orange, whatever the Hub says.
    static let ownOrange = Color(red: 224 / 255, green: 85 / 255, blue: 4 / 255)
    /// The dark slate the app icon sits on — used as a logo backdrop tint.
    static let brandSlate = Color(red: 15 / 255, green: 23 / 255, blue: 42 / 255)
}

/// The Appearance choice under Advanced — Light, Dark or Match my device.
///
/// ⚠️ **`.light` is the default, not "follow the system".** The suite's standing
/// rule is that every app opens light until the user explicitly picks otherwise;
/// this client used to follow the OS with no choice at all. The Android client
/// (`Theme.kt`) and the browser client (`index.html`) carry the same three
/// choices with the same labels and the same stored words.
/// The suite rule for folds (Click-opened panels scroll fully on screen): when a
/// fold opens, scroll until what it revealed is on screen. Give the revealed
/// view `.id(id)` inside a `ScrollViewReader`, and call this from
/// `.onChange(of: open)`. The short wait lets the fold lay out first.
func reveal(_ id: String, in proxy: ScrollViewProxy, when open: Bool) {
    guard open else { return }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) {
        withAnimation(.easeInOut(duration: 0.3)) { proxy.scrollTo(id, anchor: .bottom) }
    }
}

enum Appearance: String, CaseIterable, Identifiable {
    case light, dark, system

    /// The UserDefaults key, shared by the root (which applies it) and the
    /// Advanced picker (which changes it). A missing or unknown value reads as
    /// `.light`, because `@AppStorage` falls back to its default.
    static let storageKey = "appearance"

    var id: String { rawValue }

    var label: String {
        switch self {
        case .light:  "Light"
        case .dark:   "Dark"
        case .system: "Match my device"
        }
    }

    /// What `.preferredColorScheme` gets — nil means "no preference", so the
    /// window follows the device.
    var colorScheme: ColorScheme? {
        switch self {
        case .light:  .light
        case .dark:   .dark
        case .system: nil
        }
    }

    var interfaceStyle: UIUserInterfaceStyle {
        switch self {
        case .light:  .light
        case .dark:   .dark
        case .system: .unspecified
        }
    }
}

extension Mode {
    /// Short title shown in pickers, saved-host subtitles and connected headers.
    var label: String {
        switch self {
        case .clicker:      "Clicker"
        case .viewer:       "Mirror"
        case .control:      "Remote control"
        case .trackpad:     "Trackpad"
        case .secondScreen: "Second screen"
        }
    }

    /// One-line description of what the mode does (mode picker).
    var subtitle: String {
        switch self {
        case .clicker:      "Presentation remote: next, previous, blank and slide previews"
        case .viewer:       "Watch the host's screen (view only)"
        case .control:      "See the screen and control it (mouse + keys)"
        case .trackpad:     "Use the phone as a touchpad: move, tap and scroll"
        case .secondScreen: "Use the phone as an extra display (needs a virtual-display driver on the PC)"
        }
    }

    /// SF Symbol that represents the mode in lists and headers.
    var systemImage: String {
        switch self {
        case .clicker:      "rectangle.on.rectangle.angled"
        case .viewer:       "eye"
        case .control:      "cursorarrow.motionlines"
        case .trackpad:     "hand.draw"
        case .secondScreen: "display.2"
        }
    }
}

/// Resolve a stored raw mode string to its display label (saved hosts may have an
/// empty/unknown mode, in which case the raw text is shown as-is).
func modeLabel(_ raw: String) -> String {
    Mode(rawValue: raw)?.label ?? raw
}

/// The bar across the top of a connected (non-streaming) screen: a tappable mode
/// chip on the left to go back and re-pick, and a Disconnect button on the right.
/// Shared by the Clicker and Trackpad screens so both read identically.
struct ConnectedHeader: View {
    let mode: Mode
    var onSwitchMode: (() -> Void)? = nil
    let onDisconnect: () -> Void
    /// Laid over the computer's picture, which can be any colour: solid buttons
    /// (as Android's), since the tinted ones could not be read there.
    var overPicture = false

    var body: some View {
        HStack(spacing: 12) {
            Button { onSwitchMode?() } label: {
                HStack(spacing: 6) {
                    Image(systemName: mode.systemImage)
                    Text(mode.label).fontWeight(.semibold)
                    if onSwitchMode != nil {
                        Image(systemName: "chevron.down").font(.caption2.weight(.bold))
                    }
                }
                .font(.subheadline)
                .padding(.horizontal, 12).padding(.vertical, 7)
                .background(overPicture ? Color(hex: 0xFFE4D3) : Color.brandOrange.opacity(0.12), in: Capsule())
                .foregroundStyle(overPicture ? Color(hex: 0x431407) : Color.brandOrange)
            }
            .buttonStyle(.plain)
            .disabled(onSwitchMode == nil)

            Spacer()

            if overPicture {
                Button(role: .destructive, action: onDisconnect) {
                    Text("Disconnect").font(.subheadline.weight(.semibold))
                        .padding(.horizontal, 14).padding(.vertical, 7)
                        .background(Color(hex: 0xB91C1C), in: Capsule())
                        .foregroundStyle(.white)
                }
                .buttonStyle(.plain)
            } else {
                Button(role: .destructive, action: onDisconnect) {
                    Text("Disconnect").fontWeight(.medium)
                }
                .buttonStyle(.bordered)
                .tint(.red)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }
}
