import Observation
import SwiftUI
import UIKit

/// The suite theme colour picked in UNI·SIM Hub (James, 2026-12-11: "Continue
/// with app theming on universal apps via the hub e.g. screens, family").
///
/// The Hub (and every suite app built on `@unisim/sdk`) keeps the choice in the
/// suite's shared Keychain group: a generic password, service
/// `co.uk.unisim.suite.auth`, account `universal:theme-colour`, value one of the
/// eight ids below, absent for "each app's own colour". That is the SDK's
/// `UnisimSuiteAuthPlugin` (`THEME_COLOUR_KEY` in its `themeColour.ts`); this
/// file reads the same item from Swift. ⚠️ It needs the
/// `$(AppIdentifierPrefix)co.uk.unisim.suite` group in ScreenExtender.entitlements,
/// or the read finds nothing and says nothing.
///
/// `Color.brandOrange` (Theme.swift) asks `accent`, and because this class is
/// `@Observable` every view that drew with it redraws when the colour changes.
/// Read at launch and each time the app comes back to the front, which is when
/// a change made in the Hub can have happened.
///
/// The home-screen icon follows as well: `AppIcon-red` … `AppIcon-pink`
/// (scripts/app-icon.mjs, named in ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES).
/// iOS shows its own alert on each change, and only lets an app change its
/// icon while it is active, so a refusal is tried again a few times.
@Observable
final class SuiteTheme {
    static let shared = SuiteTheme()

    /// The chosen colour's id, or nil for Screens' own orange.
    private(set) var id: String?

    /// Two shades of each colour, the SDK's `THEME_COLOURS` (Tailwind) roles:
    /// `fill`/`ink` = 700 in light (≥ 4.5:1 with white, and as text on a light
    /// page), `inkDark` = 400 in dark (≥ 4.5:1 as text on a dark page).
    private static let shades: [String: (light: UInt32, dark: UInt32)] = [
        "red": (0xB91C1C, 0xF87171),
        "orange": (0xC2410C, 0xFB923C),
        "gold": (0xB45309, 0xFBBF24),
        "green": (0x047857, 0x34D399),
        "teal": (0x0F766E, 0x2DD4BF),
        "blue": (0x1D4ED8, 0x60A5FA),
        "purple": (0x6D28D9, 0xA78BFA),
        "pink": (0xBE185D, 0xF472B6),
    ]

    /// The in-app logo: the app icon, in the chosen colour like the home-screen
    /// icon (`AppLogo-<id>`), or Screens' own (`AppLogo`). Both drawn by
    /// scripts/app-icon.mjs.
    var logoName: String { id.map { "AppLogo-\($0)" } ?? "AppLogo" }

    /// The chosen colour as a FILL with white on it (the SDK's `fill`, 700 in
    /// both schemes); nil = Screens' own. ⚠️ Never `accent` for a fill: in dark
    /// it is the 400, and white on gold, green or teal 400 is under 2:1.
    var fill: Color? {
        guard let id, let s = Self.shades[id] else { return nil }
        return Color(uiColor: Self.uiColor(s.light))
    }

    /// The chosen colour as TEXT or a line (700 light, 400 dark); nil = Screens' own.
    var accent: Color? {
        guard let id, let s = Self.shades[id] else { return nil }
        return Color(uiColor: UIColor { trait in
            Self.uiColor(trait.userInterfaceStyle == .dark ? s.dark : s.light)
        })
    }

    private static func uiColor(_ hex: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }

    private init() {
        id = Self.readShared()
    }

    /// Re-read the shared choice; switch the icon if it no longer matches.
    func refresh() {
        let now = Self.readShared()
        if now != id { id = now }
        syncIcon(tries: 0)
    }

    private static func readShared() -> String? {
        // No access group in the query: it searches every group the app may
        // read, the suite's included.
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "co.uk.unisim.suite.auth",
            kSecAttrAccount as String: "universal:theme-colour",
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data,
              let value = String(data: data, encoding: .utf8),
              shades[value] != nil else { return nil }
        return value
    }

    private func syncIcon(tries: Int) {
        let app = UIApplication.shared
        guard app.supportsAlternateIcons else { return }
        let want = id.map { "AppIcon-\($0)" }
        guard app.alternateIconName != want else { return }
        guard app.applicationState == .active else {
            retryIcon(tries: tries)
            return
        }
        app.setAlternateIconName(want) { [weak self] error in
            if error != nil { DispatchQueue.main.async { self?.retryIcon(tries: tries) } }
        }
    }

    /// 0.5 s, 1 s, 2 s, 4 s, 8 s, 16 s, as the SDK does (0.278.1).
    private func retryIcon(tries: Int) {
        guard tries < 6 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5 * pow(2, Double(tries))) { [weak self] in
            self?.syncIcon(tries: tries + 1)
        }
    }
}
