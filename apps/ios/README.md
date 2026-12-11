# Universal Screens — iOS app

A SwiftUI client that connects to an `extender-host` as a **presentation
clicker**, mirroring the Android app. It drives the shared Rust core through the C
ABI in `crates/mobile-ffi` (`extender_ffi.h`).

> **Status: builds, installs and runs on a real iPhone.** Last confirmed
> **2026-08-29** on iPhone JPM (an iPhone 15 Pro) — built, installed and launched
> with the flow below, and the owner confirmed the **Orange tile icon** and
> **Advanced ▸ About this app** on the device. Before that, **2026-08-24** —
> built, signed (team ZH9C5TS86A, automatic provisioning), installed with
> `devicectl`, launched, and observed completing the handshake against
> `extender-host-macos`:
>
> ```
> client 192.168.4.39 hello: 1920x1080, mode ControlOnly, platform Ios, device "iPhone"
> ```
>
> This block used to read *"scaffold — not built … authored on Windows without
> Xcode"*. That stopped being true no later than June 2026, and a stale status
> line is worse than none: it invites the next person to treat working code as
> unproven, or to rebuild scaffolding that already exists.

> ⚠️ **Rebuild the xcframework whenever the Rust side moves.** It is gitignored,
> so a fresh clone has none, and a stale one is worse than a missing one — it
> links and installs happily and then fails at the protocol. The copy on this Mac
> predated the Noise transport encryption (`081c168`) by six weeks and had to be
> rebuilt before the app would talk to a current host. If a connection fails right
> after a `crates/` change, suspect this first.
>
> It happened AGAIN on **2026-08-28**: the framework was dated 24 Aug and
> `crates/transport` had moved on 26 Aug (`570fe89`, the Noise tunnel lifted off
> the socket). Twice in a fortnight is not bad luck — the check is cheap, so make
> it a habit rather than a diagnosis:
>
> ```bash
> stat -f '%Sm %N' -t '%Y-%m-%d' apps/ios/libs/ExtenderMobile.xcframework
> git -C . log -1 --format=%ad --date=short -- crates/transport crates/core crates/protocol
> ```
>
> If the second date is newer than the first, rebuild before you build the app.
>
> ⚠️ **Compare against those crates, not `crates/`.** The prose above says "a
> `crates/` change" and that reading cries wolf: on **2026-08-29** the framework
> (28 Aug) looked stale against a `crates/` log showing changes the same day, but
> every commit in the gap was **host-only** — `host-linux`, `host-macos`,
> `host-ui`, `host-windows` and icon assets, none of which the mobile framework
> compiles from. The shared crates had last moved on 26 Aug, *before* the build,
> so it was current and the app went to the phone in two minutes instead of a
> Rust release build. The command is right; only widen it if `mobile-ffi` grows a
> new dependency.

## What's here

```
apps/ios/
  ScreenExtender/
    ScreenExtenderApp.swift          # @main App
    ContentView.swift                # connect → clicker
    ConnectView.swift                # host ip:port entry
    ClickerView.swift                # Prev/Next, slide preview, Scan deck, window picker, More options
    StreamView.swift                 # viewer / full-control: VideoToolbox + touch forwarding
    VideoDecoder.swift               # Annex-B H.264/HEVC -> AVSampleBufferDisplayLayer
    ExtenderSession.swift            # Swift wrapper over the C FFI (+ event pump)
    ConnectionStore.swift            # saved-connection persistence (UserDefaults)
    KnowledgeView.swift              # Advanced ▸ Knowledge base: parser + reader
    HidKeys.swift                    # HID usage ids for the clicker
    ScreenExtender-Bridging-Header.h # imports extender_ffi.h
```

The clicker connects in **control-only** mode (input only, no video) and is at
feature parity with the Android clicker: slide preview (current + previous/next),
**Scan deck** look-ahead, a **window picker**, and a **Start-show-on-focus (F5)**
toggle. The connect screen remembers hosts (saved connections with an OS icon;
swipe to hide / delete). Viewer and full-control modes decode the stream with
`VideoToolbox` into an `AVSampleBufferDisplayLayer` (full-control also forwards
touches) — **drafted but unverified**; the decode path wants on-device testing.

## Building the Rust static library

Build `extender-mobile-ffi` (a `staticlib`) for the iOS targets and bundle the
slices into an `.xcframework`:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cargo install cargo-lipo   # optional helper; or build each target with cargo

# Device + simulator slices:
cargo build -p extender-mobile-ffi --release --target aarch64-apple-ios
cargo build -p extender-mobile-ffi --release --target aarch64-apple-ios-sim

# Wrap into an xcframework the Xcode project can link:
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libextender_mobile.a \
      -headers crates/mobile-ffi/include \
  -library target/aarch64-apple-ios-sim/release/libextender_mobile.a \
      -headers crates/mobile-ffi/include \
  -output apps/ios/libs/ExtenderMobile.xcframework
```

(Must be done on a Mac — the iOS targets need the Apple SDKs.)

⚠️ The library is `libextender_mobile_ffi.a`, not `libextender_mobile.a` as the
commands above once said — `-create-xcframework` fails on the wrong name.

## Build and run on a connected iPhone

```bash
cd /Users/jamesmarkey/Github/UNISIM/Universal_Apps/Universal_Screens/apps/ios
xcrun devicectl list devices          # find your device's identifier
xcodegen generate
xcodebuild -project ScreenExtender.xcodeproj -scheme ScreenExtender \
  -configuration Debug -destination 'id=YOUR_DEVICE_ID' \
  -allowProvisioningUpdates -derivedDataPath build/dd build
xcrun devicectl device install app --device YOUR_DEVICE_ID \
  build/dd/Build/Products/Debug-iphoneos/ScreenExtender.app
xcrun devicectl device process launch --device YOUR_DEVICE_ID \
  com.universalsim.screenextender
```

**Simulator builds work on an Apple Silicon Mac** — the xcframework's
`ios-arm64-simulator` slice is all it needs. (This section used to say "device
builds only" because there is no x86_64 slice; that only matters on an Intel
Mac.) Built and run this way on 2026-09-29:

```bash
cd /Users/jamesmarkey/Github/UNISIM/Universal_Apps/Universal_Screens/apps/ios
xcodebuild -project ScreenExtender.xcodeproj -scheme ScreenExtender \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' -configuration Debug \
  -derivedDataPath build/sim CODE_SIGNING_ALLOWED=NO build
xcrun simctl install booted build/sim/Build/Products/Debug-iphonesimulator/ScreenExtender.app
xcrun simctl launch booted com.universalsim.screenextender -openKnowledgeBase list
```

`-openKnowledgeBase list` (or an article id such as `connecting`) opens the
knowledge base at start, and `-kb_language fr` / `-appearance dark` pick the
reader's language and the theme — **Debug builds only** (`#if DEBUG`), so the
reader can be screenshotted without tapping through Advanced.

## The UNI·SIM Hub theme colour (2026-12-11)

When a theme colour is picked in UNI·SIM Hub, the app's accent and its
home-screen icon follow it; "each app's own colour" puts the orange back.

- `SuiteTheme.swift` reads the choice from the suite's shared Keychain group
  (service `co.uk.unisim.suite.auth`, account `universal:theme-colour`, the
  same item `@unisim/sdk`'s `UnisimSuiteAuth` plugin writes) at launch and each
  time the app comes to the front. `Color.brandOrange` (text, icons, lines: the
  colour's 700 in light, 400 in dark) and `Color.brandFill` (anything with
  white on it, and the root `.tint` that prominent buttons use: 700 in both)
  ask it, so every view that drew in orange takes the colour. ⚠️ Never
  `brandOrange` behind white text: white on gold, green or teal 400 is under 2:1.
- ⚠️ It needs `ScreenExtender.entitlements`
  (`$(AppIdentifierPrefix)co.uk.unisim.suite`, named in `project.yml`).
  Without it the read finds nothing and says nothing: the app just stays orange.
- The icons are `AppIcon-red … AppIcon-pink` in the asset catalogue, drawn by
  `scripts/app-icon.mjs` (`IOS_THEMES=1` writes only them) and named in
  `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`. iOS shows its own alert on
  each icon change.
- The in-app logo (`AppLogo`, five places) is the app icon since 2026-12-11,
  and takes the colour too (`AppLogo-<id>`, `SuiteTheme.logoName`). Android's
  `drawable/app_icon.png` is the same icon in Screens' own colours.
- Android does not follow: reading the suite's store there needs the suite's
  signing key and its `SUITE_AUTH` permission, and the other suite apps have no
  alternate icons on Android either.

## Knowledge base

**Advanced ▸ Knowledge base**, just above About, as on Android and in the
browser client. ⚠️ **The articles are not in this folder.** `project.yml`
copies `../web/knowledge/` into the bundle as a folder reference, so the app
reads the same `<lang>.md` files every other client does; edit them there. The
parser in `KnowledgeView.swift` is a port of `apps/web/src/knowledge.js` and the
Android client's `Knowledge.kt` — keep the three in step. The chosen language is
saved as `kb_language` in UserDefaults; unset, it follows the device.

## Assembling the Xcode project

1. **New → Project → iOS App** named `ScreenExtender` (SwiftUI, Swift). Put it in
   `apps/ios/` (or point it at these sources).
2. **Add the Swift files** in `ScreenExtender/` to the target (delete Xcode's
   generated `ContentView.swift` / `App.swift` first to avoid duplicates).
3. **Bridging header:** Build Settings → *Objective-C Bridging Header* →
   `apps/ios/ScreenExtender/ScreenExtender-Bridging-Header.h`. Add
   `crates/mobile-ffi/include` to *Header Search Paths*.
4. **Link the library:** add `ExtenderMobile.xcframework` (from the step above) to
   *Frameworks, Libraries, and Embedded Content*.
5. **Local network:** add `NSLocalNetworkUsageDescription` to Info.plist (iOS gates
   LAN access); the user is prompted on first connect.
6. **Run** on a device or simulator, enter the host's `ip:port`, and Connect. Tap
   ◀ / ▶ to drive slides. (For the Windows host, run
   `cargo run -p extender-host-windows`.)

## Remaining work

- **The VideoToolbox path is the unverified part** — `VideoDecoder` (Annex-B →
  AVCC, format description from parameter sets, sample-buffer enqueue) still
  wants a live stream to validate and tune (frame pacing, error recovery). The
  clicker path is exercised on device; the decode path is not.

  ⚠️ This section used to open "the whole Swift app is an unbuilt scaffold (no
  Xcode/Mac here)" — untrue since June 2026 and flatly contradicted by the status
  block at the top of this file. Two contradicting claims in one README is worse
  than either alone: it leaves the reader to guess which half rotted.

The C ABI (`extender-mobile-ffi`) is at parity with `crates/android-jni`: the
`Snapshot` / `HostInfo` / `WindowList` events and the `ScanDeck` / `ListWindows` /
`FocusWindow` sends are all exposed.
