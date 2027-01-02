# Claude session handover

Newest entry first. Each dated `## Update` overrides anything older that conflicts.
A `SessionStart` hook injects the top ~150 lines into new sessions, so keep the
newest entry at the top. Insert below this paragraph: never anchor an insert on
the string `## Update`, which first matches the backticked one in this sentence.

## Update — 2027-01-02 (Linux keeps running with its window closed; not released)

- **Linux host:** with an easy connect device, closing the window minimises it and the host goes on serving; it starts at sign-in from an autostart entry; one copy at a time (`crates/host-linux/src/background.rs`, docs/LINUX-APP.md). Run only in a container with a virtual X screen and Openbox: not a real desktop, a real AppImage or Wayland.
- **Connect link:** both phone apps already read the PIN after the `#`, and have since June 2026 (checked on an Android emulator against a real handshake, and the iPhone's parser on its own). ⚠️ The hosts still send it in the query. Before they switch, the website's `/screens/connect` page must read `pin` from the fragment for its "Open in the app" button. Then `connect_url` changes in `crates/host-ui/src/lib.rs` and `crates/host-linux/src/gui.rs`.
- **Android:** a connect link waits for the welcome card to close, so Back closes the card first.
- **Browser client:** Delete also forgets a pairing from before addresses were noted, when only one can match.
- **Mac signing:** the renewal steps are in docs/MACOS-APP.md. Pick G2, and never revoke the old certificate.

## Update — 2026-12-25 (Talk timer, Paste, shortcuts by layout; in the code, not released)

- **Phones (next builds, after 1.0):** a talk timer in the Clicker (`TalkTimer`), Paste in Remote control's key row (`PastedText`: typed as short pieces, because a Mac takes 20 UTF-16 units at a time), Prev / Next that fit a 375 point screen, and a vanished computer noticed within 40 seconds (`UNANSWERED_LIMIT`; rebuild the `.so`s and xcframework to get it).
- **Hosts (next release):** Mac and Linux press a phone's shortcuts by letter on the layout in use (`layout.rs` in each); the Mac goes by its Computer Name; Linux has Connected now with Disconnect; stopping, restarting or forgetting devices ends open connections, and a restart keeps its port.
- **Browser client:** the screen stays on during a session (`awake.js`). Live only after `scripts/publish-web-client.sh`.
- ⚠️ The Mac's layout table can only be read on the main thread with the event loop running, so it is refreshed there and shared.
- Checked: unit tests, the Linux host's tests in Docker against Xvfb, a type check for Windows, both phone apps compiled, the iPhone's Clicker and key row on a simulator with no computer. **Not tried** against a real computer.
- Tip: `scripts/docker-test-linux.sh` now needs `x11-xkb-utils`, for the layout test.

## Update — 2026-12-25 (Universal Screens 1.0 in TestFlight and Play internal testing; nothing submitted)

- James: "you can drive on chrome", then "yes" to four declarations (Google's two at app creation, Apple App Privacy, Apple encryption). Both store records made, builds uploaded, listings and pictures in. State and what is left: `Docs_UNI_SIM/store-listings/universal-screens.md`.
- James then said yes to the Play declarations ("yes re recs") and, separately, to IARC's terms: **all App content is done**, category Tools, France off, everything unsent. Android 1.0 is now **(10001)** on internal testing (current globe logo in its bar).
- **Second screen is in the pictures and the banner** (James): picture 05 lies the phone on its side, 07 opens "More options". Listing text corrected at both stores (Linux needs X11, Windows second screen needs a driver). Apple's review notes answer the nine 4.3 questions; answer 4 says only our own team has tested.
- ⚠️ **Play refuses `--review console` for this app**: once the app is no longer a draft, any API upload or listing push is sent for review by itself. While it's a draft with no closed, open or production release, nothing can go.
- **Left before any review:** James tries both builds, then says when to submit, one app at a time (Universal Jukebox was due first).
- `asc-app-setup.mjs` has `--exclude FRA` (comma list of territories to leave out).

## Update — 2026-12-24 (No suite switcher in the apps)

- James: take the suite switcher out of the installed apps, Screens named. The name in the top bar is a plain title on Mac, Windows and Android (the iPhone's already was). `SIBLING_APPS`, `nav_title_chevron` and the shared `OPENSOURCE_*` constants are gone; the website keeps its links.
- The Android 1.0 bundle in `dist/store-1.0/` and pictures 05 and 06 were remade from it. Not released. James's own Mac has it (0.8, installed 2026-12-24, 0.7 in `~/unisim-backups/`); everyone else keeps the menu until the next version.

## Update — 2026-12-24 (Phone apps prepared for the App Store and Google Play; nothing submitted)

- **James asked for both stores to be prepared, no final submit.** Everything is in `Docs_UNI_SIM/store-listings/universal-screens.md` (records, review notes, encryption answer, how to re-make the pictures).
- **New ID on both phones: `uk.co.unisim.screens`, 1.0 (10000).** The Kotlin namespace stays `com.universalsim.extender`: the JNI symbols are built from it. The old test apps are separate apps, for James to delete.
- **iPhone:** iPhone only; no switcher or changelog links in the bar (4.3); in Remote control nothing covers Disconnect and the buttons are solid over the picture; status bar hidden there.
- **Android:** targets 36, AGP 8.9.1, Gradle 8.11.1, release signing from the environment (`universal-pdf-upload.jks`), `allowBackup` off (saved PINs went to Google's backup). Keyboard, zoom and field-following re-run on the A065 at target 36: unchanged.
- **Packages:** `dist/store-1.0/` (gitignored). The `.ipa` and `.aab` are not uploaded: neither store has the app record, which only James can create.
- **Next:** James creates both records and does the first Play upload with Universal PDF's signing key; then upload to internal TestFlight, push both listings, check Play's key. He answers Apple's encryption question. France off until ANSSI.
- **When public:** the store-links table in store-listings/README ("When an app goes public on a store").

## Update — 2026-12-23 (Android follows the field being typed in; both phones show all of it)

- James: "yes". The JNI bridge now passes `StreamEvent::Focus` as kind 5 (it was dropped), Kotlin gets it as `FrameSink.onFocus`. ⚠️ The Kotlin pump ends the stream on a kind it doesn't know, so the `.so` and the app must be built together.
- `RemotePlacement.kt` (moved out of `MainActivity.kt`): `showing()` is the iPhone's `showField`, and `RemoteMove` is the way from one placement to the next. Both ends follow the area, and it aims for where the keyboard will stop (`imeAnimationTarget`), so the slide and the move to the field are one motion.
- **Changed on both phones:** all of the field is shown when it fits, not only its middle; a zoomed picture may come down clear of the top bar, by a pinch or pan too, because a browser's address bar ended up behind it; the gesture hint hides while typing.
- **Checked:** new `RemotePlacementTest`; the A065 and the iPhone simulator against a stand-in host with fields at the bottom, top left and right, zoomed and not; the A065's motion frame by frame. Installed on the A065 and iPhone JPM (Debug). Neither tried against a real computer since this change.

## Update — 2026-12-23 (Android Remote control run on the A065; two faults fixed)

- First run of the key row, shortcuts and picture-on-the-keys on a real Android phone (Debug build, against a stand-in host over `adb reverse`, Gboard). Tab, plain letters, Cmd+C, cancel, Cmd+Shift+Z, held arrow and a tap after it, tap-to-click, pinch zoom and the zoom reset all sent the right thing.
- **The keyboard covered half of Left / Right.** With no soft input mode set, Android moved the window down by the status bar as well as `imePadding`. `RemoteControlLayer` now sets `ADJUST_RESIZE` while it is open and puts the old mode back; other screens are unchanged.
- **The picture hopped for one frame as the keyboard opened**, because its offset was set in a `LaunchedEffect`. It is now worked out in `graphicsLayer` from `chosen`.
- ⚠️ **`jniLibs` had gone stale** (20 December, before protocol v13), so tap-to-click would not have worked. Rebuilt with `cargo ndk` for all three ABIs. Rebuild it whenever `crates/` moves.
- Test tip: `sendevent` is refused on this phone; a small dex run with `app_process` can inject two fingers through `InputManagerGlobal`.
- Not tried: Android against a real computer.

## Update — 2026-12-23 (v0.8 released: Remote control shortcuts)

- James: "Yes". Tag `v0.8` on `9048408`; GitHub release, downloads.unisim.co.uk (each file fetched back and compared, `latest.json` last), the Screens page checksums and changelog 2026.12.23.3. For the Mac this is `Held` (`4a0a5bc`); Windows and Linux are 0.7 with a new number.
- ⚠️ **The Mac DMG was built and notarised on James's Mac again** (no `macos-26` runner for 4 minutes, job cancelled). Don't re-run it: the checksum would stop matching.
- James's Mac runs a local build numbered 0.7, so the update card should offer 0.8 on the next launch. Nobody has seen the card yet.
- The phone apps with the key row, shortcuts and the picture on the keys are on iPhone JPM as Debug only; Android has not been run.

## Update — 2026-12-23 (Remote control: the picture stands on the keys; NOT in a store build)

- James tried the key row and shortcuts build: "Keys work great but it makes the screen jump far too much, it should meet the top of the keys bar." His recording: opening the keyboard took the zoom from 3.1× to 4× and centred the field, leaving a black gap over the keys.
- **New rule, `RemotePlacement` on both phones:** the zoom and pan chosen by hand are kept with the area they were chosen in, and the picture is placed from that as the area shrinks and grows, so what was at the bottom edge stays there, sliding with the bar, and it returns exactly. It can't be panned past its own edge. One too short to fill the space stands on the keys while typing.
- **iPhone, following the field:** `showField` replaces `followFocus`. Moves only when the field is out of sight, and only as far as needed; never changes a zoom already chosen. From 1× it still zooms to the field once (James, 2026-12-20). Android has never followed the field.
- **Zoom chip:** far left, just "5×"; a tap resets.
- **Checked:** iPhone simulator with a stand-in host streaming a test picture, on-screen keyboard up, still shots and the animation frame by frame. Installed on iPhone JPM (Debug). Android compiles only.

## Update — 2026-12-22 (Remote control shortcuts: Cmd, Ctrl, Shift, Alt; NOT released)

- **Key row modifiers (`4a0a5bc`)**, James: "yes". After the arrows: Cmd Shift Option Ctrl for a Mac, Ctrl Shift Alt Win (Super on Linux) otherwise, named from `HostInfo` (the iPhone now saves it from Remote control too, as Android did). Tap one, it lights, the next key goes with it; tap again to cancel. Several can be lit. Sent as ordinary `Input::Key` 0xE0 to 0xE3 around each key, so no protocol change and nothing is held between keys. A letter with a modifier goes as a key (`HidKeys.key(for:)` / `keyFor`); a character without a key drops the modifier and is typed.
- **Mac host:** `Held` in `host.rs` keeps the session's modifiers and stamps them on every key and typed text, because Quartz fills them in from a state that lags behind keys posted back to back. Released if the phone drops. The public 0.7 lacks this, so a shortcut there may misfire. Windows and Linux needed nothing.
- **Repeat is our own timer now**, not `buttonRepeatBehavior`, which doesn't say when a hold ends. A tap right after a hold was swallowed at first; fixed.
- **Checked:** real taps, holds and scrolls by XCUITest in the simulator against a recording stand-in for the host: Cmd+C then a plain d, cancel, Cmd+Shift+Z, Shift + held arrow, taps after a hold. Unit tests for `Held`. Android compiles only.
- ⚠️ **Not checked: a shortcut landing in a real Mac app.** The Mac was locked, and keys posted then go to the password box. Check `CGSSessionScreenIsLocked` before any test that injects keys.
- Letters go by key position (US/UK layout): on an AZERTY Mac or Linux, Cmd+A would press Q. `crates/host` (the development host) has its own key injection without `Held`.
- Installed: iPhone JPM (Debug), and James's Mac as 0.7 plus this (backup of the 0.6 build in `~/unisim-backups/`).

## Update — 2026-12-22 (v0.7 released: the Mac crash fix)

- James: "go ahead". Tag `v0.7` on `efcb04c`; GitHub release, downloads.unisim.co.uk (each file fetched back and compared, `latest.json` last), the Screens page checksums and changelog 2026.12.22.21. Windows and Linux are 0.6 with a new number.
- ⚠️ **The Mac DMG was again built and notarised on James's Mac.** No `macos-26` runner for 5 minutes (0.6: twice, 15 minutes each), so the job was cancelled. Don't re-run it: the DMG's checksum would stop matching the page and `latest.json`. Check for a runner early at the next release, and cancel the job before building by hand.
- **Release notes:** each platform's workflow writes the GitHub release body and only one survives. Written by hand for 0.6 and 0.7 with `gh release edit --notes-file`.
- `the_live_feed_offers_an_older_build_its_installer` (ignored by default) passes against the 0.7 feed. James's Mac is on 0.6, so the update card should show there on the next launch; nobody has seen it yet.

## Update — 2026-12-22 (Remote control key row; a Mac host crash fixed)

- **Crash in the released 0.5 and 0.6 for Mac, fixed in `1e89a6f`, released in 0.7 (above).** The host aborted at 17:46 mid-session (crash report `extender-host-macos-2026-12-22-174611.ips`). `focus-watch` asks what has the keyboard focus from its own thread; when Universal Screens itself was in front, macOS answered in-process and ran AccessKit's `focus` off the main thread, where a RefCell was already borrowed. `focused_in` now looks up the focused app first and never asks our own. Checked: the new lookup returns the same element as the old for TextEdit, from a window app. A plain CLI probe gets -25204 for every system-wide query, so don't judge it from one.
- **Key row (James: "keyboard functions to do common things like tab, arrow directions"):** above Left / Right while the phone keyboard is up. Esc, Tab, arrows; scroll for Del, Home, End, Pg Up, Pg Dn. Arrows, Del and page keys repeat when held. iPhone `RemoteKeyRow` in `RemoteKeyboard.swift`, Android `RemoteKeyRow.kt`; the picture area gives up the row's height. No protocol or host change. Seen in the simulator; installed on iPhone JPM (Debug). Android compiles only. Pressing the keys against a computer: not tried.
- **Not in it:** Cmd / Ctrl / Alt / Shift. Shortcuts such as copy need held modifiers, and typed letters go as text, so they'd need sending as keys.
- **Nearby + Saved (`d5ff40f`) checked:** it was already on iPhone JPM since the 21 December build. In the simulator the Mac shows once, in Saved, with the Nearby chip, at the right address and at an old one. Pairing is by key, so a new address doesn't bring the PIN back (by code reading).
- **Seen on the way:** `host_name()` is `hostname`, which on this Mac is just "Mac". Two Macs called that would match each other's saved row by name.
- Mac: 0.6 plus the crash fix installed (backup in `~/unisim-backups/`), so the "newer version" card can now be seen only when 0.7 is out.

## Update — 2026-12-22 (v0.6 released: the Mac jam fix and a session log)

- James reconnected from the iPhone on the fixed build ("Worked"), then said yes to the log and to releasing. Tag `v0.6` on `2bdd1dd`; GitHub release, downloads.unisim.co.uk (installers first, `latest.json` last, each file fetched back and compared), the Screens page checksums and changelog 2026.12.22.18.
- **Session log:** `crates/host-ui/src/log.rs`, used by all three hosts. `UniversalScreens/host-log.txt` in the local data folder (Mac `~/Library/Application Support`, Windows `%LOCALAPPDATA%`, Linux `~/.local/share`), UTC, 256 KB then one `.old`. Started by `serve_loop`; silent in tests. ⚠️ Never log the PIN, typing or screen content (PRIVACY.md says so). **When a session drops, read this first.**
- **Checked on the Mac** with a headless host on another port: a hang-up, a reset, and a mirror client that stopped reading for 16 s then dropped; the next client was served at once. Windows and Linux: CI builds and tests only; nobody has seen their log file.
- ⚠️ **The Mac DMG was built on James's Mac, not by CI.** GitHub had no `macos-26` runner free twice ("not acquired by Runner"), 15 minutes each. Same script, from the tag, with `REQUIRE_SIGNING=1`; notarised and stapled. Don't re-run that failed job: it would replace the DMG with one whose checksum no longer matches the page and `latest.json`.
- SHA-256: exe `791aba31…`, dmg `0586a51c…`, AppImage `799b9391…` (in full in `latest.json`).
- James's Mac was left on 0.5 on purpose, so the "newer version is out" card can be seen for the first time.

## Update — 2026-12-22 (Mac host: a dropped phone no longer jams it)

- James: Remote control from the iPhone worked, dropped, then every Retry said "Something answered at that address, but it isn't Universal Screens". The Mac app was running and port 9000 still listening.
- **Cause (from a `sample` of the stuck process):** a deadlock when a video session ends. The capture callback was parked in `tx.send` on the full two-frame channel; `serve_video` still held `rx` and waited for that callback in `dispatch_async_and_wait`. `serve_session` never returned, so the accept loop never served anyone again.
- **Fix:** `host.rs` `end_capture` drops `rx` before stopping the capture and running the barrier. Same one-line fix in the CLI host (`crates/host`). The regression test hangs on the old order and passes on the new one.
- **Not known:** why the first connection dropped. The app launched from Finder keeps no log of its prints, and the system log has nothing on it. A log file for the hosts would answer it next time.
- The released Mac 0.5 has this bug; fixed in 0.6 (above). Windows and Linux don't use this capture code.

## Update — 2026-12-22 (v0.5 released; the newer-version notice)

- James: "yes" to publishing and the update notice (desktop-apps rules 1.15 and 1.17).
- **v0.5 is out on all three platforms.** The tag `v0.5` on `5c10fd3` ran the Windows, Linux and macOS workflows, all green. The Mac build is Developer ID signed and notarised, and that run is also the first Mac build of today's Windows-written Mac changes (hover menus, window-size rescue, update card). The GitHub release has six assets, and all three `.sha256` files matched the downloaded files.
- **downloads.unisim.co.uk/universal-screens/** has the three 0.5 installers and `latest.json` (0.5), uploaded with wrangler to `unisim-downloads` (installers first, feed last, the feed `no-cache`). Fetched back live: HTTP 200, the right content types, sha256 match, and the listing shows only 0.5. SHA-256: `Setup-0.5.exe` `5825c22818ad2fc1032ca54c0e228368c5564d8abafae19547b6883e6d434980`, `0.5.dmg` `78edb337425a1839fa43f15525eaec3a6c711a06193606c92924da0dea989205`, `0.5-x86_64.AppImage` `fdd70bb2cd1596e9399c0f29a600c60ff32276c2598d0f7da90ba5d1bdf51eed`.
- The Screens page's checksums were swapped to 0.5 in opensource-portal `6e78093` and are live. Its Windows, Mac and Linux buttons now go to `downloads.unisim.co.uk/universal-screens/` (opensource-portal `b4a487e`, James: "yes"). That folder page offers the visitor's own installer first (checked live with Windows and Mac browser identities), and the checksums box names GitHub Releases. The page's schema.org `downloadUrl` points there too.
- **Versions are two-part:** Cargo is `0.5.0` (it needs three parts). `build-installer.ps1`, `build-app-macos.sh` and `build-appimage.sh` drop a `.0` third part, and the app shows `extender_host_ui::short_version(APP_VERSION)`. The exe's FileVersion is 0.5.0, Add/Remove Programs shows 0.5, and the files are `*-0.5*`.
- **Update notice:** `host-ui/src/update.rs`. One `ureq` GET of `latest.json` per launch (10 s timeout), on a thread. If the version there is newer (compared part by part, so `0.5` beats `0.4.9`), a card at the top of the home screen offers this platform's file (`EXT` = `.exe` / `.dmg` / `.AppImage`; anything else gets the folder). It has Download and Not now buttons. Tests: 5 unit tests, plus an `#[ignore]` live-feed test that passed against the real feed. Nobody has seen the card yet: the first build that has it is 0.5, so it first shows when 0.6 is published.
- **Privacy:** About and `PRIVACY.md` now say the host asks downloads.unisim.co.uk whether a newer version is out, and that nothing about the person goes with the question. About's stale "under the 🔒 button" now says Security in Tune this app.
- The in-app "what's new" list (`host-ui` `CHANGELOG`) has the 0.5 highlights at the top.
- Installed on SPECTRE: the released 0.5.
- Changelog 2026.12.22.8.

## Update — 2026-12-22 (one copy at a time; the tiny-window fix; the playbook's rules)

- James answered every question in `Docs_UNI_SIM/desktop-apps.md` (rules 1.1–1.17), then said "Yes" to bringing Screens in line.
- **One copy (rule 1.13), Windows:** `host-windows/src/instance.rs`. `gui::run` takes the named mutex `Local\UniversalScreensHost`. A second launch finds the window titled "Universal Screens" that belongs to a process running the same exe (the title alone could match an Explorer window on the install folder), shows, restores and raises it, then exits 0. A start at sign-in exits quietly. The CLI modes take no lock. Needs the `Win32_Security` feature. Checked on SPECTRE: the second copy exited 0 and the first kept running. Mac and Linux: not done (macOS launches one copy of a bundle by itself; Linux is open).
- **Window place (rule 1.16):** eframe's `persist_window` (on by default) already saves size and position. But a window saved while minimised or hidden came back as a 64-point box at 0,0, which is what SPECTRE's `app.ron` held, and `with_min_inner_size` does not stop it at creation. `look::rescue_window_size(ctx, normal, min)` resets it to the normal size, centred, on the first frame (all three hosts; the floor is also set). Checked: the window now reopens 440×720 (682×1136 px at 150%), centred, with the new bar and the white title bar.
- Not checked on screen: hover-open (James was using the PC, so I stopped driving the mouse). Mac and Linux changes are unbuilt here; CI builds Linux.
- Still to do for the playbook: a newer-version notice (rule 1.17) and publishing on downloads.unisim.co.uk plus GitHub Releases (rule 1.15). Both are outward-facing, so ask first.
- Changelog 2026.12.22.6.

## Update — 2026-12-22 (bar menus open on hover; the parts inside on a click)

- James: "I thought we changed it so actions opens on hover but sub menus need click". The 2026-12-21 change made every bar menu click-only, which was a misreading. The rule is only that the parts *inside* a menu need a click.
- `host-ui/src/look.rs` `hover_menu(&trigger, |ui| ...) -> bool`: it is built on egui's `BarState` / `MenuRoot`, so `ui.close_menu()` inside still works. It opens on hover or click; a click after a hover keeps it open. It closes 220 ms after the pointer leaves the trigger plus the menu (the SDK `useHoverMenu` delay), on Escape, on a click outside, or on `close_menu`. A focused text field (Use my own PIN) keeps it open. It also keeps a right-hand menu on screen.
- Used for the title switcher (now a frameless `Button`) and the Actions pill on Windows (`02b17e0`), Linux (`02b17e0`) and Mac (`d01986d`); the close delay is `dac06d1`. The pill's tooltip was dropped, because it would sit over the menu.
- ⚠️ **The Mac change was written on Windows and has not been built on a Mac.** It is the same few lines as Windows, but the next Mac session should build it, sign it and install it. CI passes for Windows and Linux.
- Windows: installed on SPECTRE (0.4.9 local build). Nobody has looked at it yet, because the PC was locked.
- The suite now has a desktop-apps playbook, `Docs_UNI_SIM/desktop-apps.md`. Screens follows its §1; its §2 lists the questions James has not answered (title-bar colour, native menu bar, close vs keep running, single instance, where builds are published, Mac signing, window size memory, updates).
- Changelog 2026.12.21.8 corrected in place: the bar's menus open when you point at them; the parts inside open on a click.

## Update — 2026-12-21 (top bar: clear space under the orange strip, items centred)

- James: "a bit of padding between top bar and lightbar, middle valign the items eg logo". The Actions pill touched the 5pt orange brand strip, and the icon and title sat higher than the pill.
- `host-ui/src/look.rs`: `NAVBAR_HEIGHT` 64, `NAVBAR_TOP` 14, `NAVBAR_BOTTOM` 8, `navbar_margin(left, right)` and `navbar_row` (a `horizontal_centered` row with egui's menu-bar button style). egui's `menu::bar` is only one button tall, so a taller item grew it downwards; that was the misalignment.
- Mac, Windows and Linux bars all use them. Mac built, signed and installed (standing yes). Windows and Linux can't be compiled on this Mac (winresource, x11rb, ring), so they are unbuilt: the change there is the same few lines.

## Update — 2026-12-21 (Windows and Linux: the website's navbar in egui, and Tune this app)

James, today: "In menu, don't open sub menus automatically, only on click. Move the security info into tune this app (new) and move advanced items into tune this app also." Then: "Can the top bar use the SDK so it's same style and form as website?" Then "yes" to both moving the home screen's Advanced fold into Tune and redrawing the bar. The Mac half is the entry below (`e73e91e`); this is the Windows (SPECTRE) and Linux half.

- **`e76e757` (Windows):** menus open their parts on a click, never on hover. New Tune this app window: Appearance (dark, follow the system), Language, Connecting (don't connect automatically, port, clear recent), Security (the "What's protected, and what isn't" summary, folded; it was the top bar's lock button), Advanced (knowledge base, About).
- **`b8ec089` (Windows + Linux):** the bar matches the SDK's `UniversalAppsNavBar`, but drawn in egui. "Use the SDK" can only mean match its tokens here: the SDK is React and the hosts are Rust/egui, so the helpers cite their SDK sources (`BAR.text`, `productNameStyle`, UserProfile.tsx `pillTriggerStyle`, TuneGlyph.tsx). When the website's bar changes, these do not follow by themselves.
  - Left: app icon + "Universal Screens ⌄" → suite switcher. Right: one slanted "Actions ⌄" pill with the Tune glyph, one menu (Restart/Start, Regenerate PIN, Use my own PIN in place, Paired devices…, the account row, Tune this app…), then the UNI·SIM mark for what's new.
  - Home screen's Advanced fold gone. Windows: Recent connections, Another computer, Remote access → Tune. Linux: Get the app, Remote access → Tune. A Nearby row's "Show here" opens Tune at Another computer.
  - Linux's old hover-opening Settings menu is replaced by the same pill and a Tune window (Appearance, Get the app, Remote access, Advanced ▸ About).
  - `qr::profile_avatar_image` deleted: the account is a row in the Actions menu now.
- **Shared helpers** in `crates/host-ui/src/look.rs`: `nav_title` (+ `nav_title_chevron`), `nav_pill`, `tune_glyph`, `bar_ink`. Any future host chrome should go through these, not redraw.
- **Verified:** Windows builds; `extender-host-ui` 61 and `extender-host-windows` 17 tests pass; CI on `b8ec089` green on all three jobs, the Linux host build included. 0.4.9 installer rebuilt and installed on SPECTRE (local test build, no version bump). **Not seen on screen:** the PC was locked, so nobody has looked at the new bar or the Tune window on Windows; the Linux GUI has never been run on a desktop.
- **Changelog:** 2026.12.21.8, four entries covering all three hosts: the navbar, Tune this app, click-only menus, and the slim scroll bar from `5e4c2c3` (not logged before).
- **Left:** James to look at the bar and Tune on Windows and the Mac. Run the Linux GUI on a real desktop.

## Update — 2026-12-21 (Mac host: the website navbar and Tune this app, as Windows b8ec089)

- **Mac host (`crates/host-macos/src/gui.rs`)**, the same as the Windows and Linux hosts in `b8ec089`/`e76e757`. James approved both on Windows.
  - **Top bar:** app icon + "Universal Screens ⌄" (`look::nav_title`, suite switcher) on the left. On the right: the slanted "Actions ⌄" pill (`look::nav_pill` through `BarState`) and the UNI·SIM mark (what's new). The avatar profile menu and the old Actions menu are gone, and so is `qr::profile_avatar_image`.
  - **The pill's one menu (`actions_menu`):** Restart/Start, Regenerate PIN, Use my own PIN (opens in place on a click), Paired devices… (`request_manage_paired`, the shared window, "in the Dock"), the account row, Tune this app….
  - **Tune this app window:** Appearance, Language, Connecting (auto-connect, port, clear recent), Security (fold), Recent connections (with Rename), Another computer, Remote access, Virtual displays (only while there are none; the list stays on the home screen while there are some), Advanced (knowledge base, About).
  - The home screen's Advanced fold is gone. A Nearby row's "Show here" opens Tune and scrolls to Another computer.
  - The footer (heart link + 🔒 Security popup) is gone too: Security lives in Tune, as on Windows.
- **Checks:** host-ui 61 and host-macos 12 tests pass; clippy shows only old warnings.
- **Installed** signed in /Applications under the standing yes (same designated requirement, previous build in `~/unisim-backups/`). Not seen on screen: `screencapture` couldn't read the window this time.

## Update — 2026-12-21 (tap-to-click: iPhone and Mac host done)

- **`92ffe89`:** the Mac host writes `Message::PointerFollowsTaps` right after StreamStart for a mirror session when `sends_pointer_follows(version)`. It already placed the pointer on `Input::MouseMove`. The iPhone (`ExtenderSession` `onPointerFollowsTaps`, `sendMouseMove`) sets `pointerFollows` in StreamView. When that's set, a quick one-finger tap in `RemoteSurfaceView` maps where the finger landed to 0..1 of the picture (`pictureSpot`: aspect-fit, scale about the centre, offset), sends the absolute move, then clicks. A tap on the bars clicks nothing. Without the message it clicks where the pointer is, as before. The hint reads "Tap to click there · drag to move the pointer · two fingers to zoom or scroll".
- **Installed:** iPhone JPM Debug (xcframework rebuilt for v13), and the signed Mac app in /Applications under the standing yes (previous backed up in `~/unisim-backups/`). Not yet tried by James against SPECTRE or the Mac.
- **Changelog:** 2026.12.21.6, one entry for the whole feature (Windows, Linux, Android, iPhone, Mac).

## Update — 2026-12-21 (Remote control: a tap clicks where the finger is — protocol v13; Windows, Linux, Android done, iOS + Mac host to do)

James: every time he taps a text field in Remote control he first forgets it's a trackpad. Agreed: a quick one-finger tap clicks where the finger is; a one-finger drag still moves the pointer relatively (fine moves); two fingers unchanged; a tap on the letterbox bars clicks nothing. `8fad49c`:
- **Protocol v13**: `Message::PointerFollowsTaps` (postcard 7), sent once after `StreamStart` to v13+ clients (`sends_pointer_follows`): "this host puts its pointer where `Input::MouseMove` says". `protocol::place_on_screen` maps 0..1 to the streamed screen's pixels (tested). Before v13 the Windows and Linux hosts ignored `MouseMove`, which is why the phones were trackpad-only.
- **Windows host**: `stream::Placement` (capture rect, filled by the stream thread) → `SetCursorPos`. Built, tests pass, installed on SPECTRE (0.4.9, no bump), not yet tried from a phone.
- **Linux host**: same, by X `WarpPointer` (`capture::warp_pointer`), not an absolute uinput device (X11/libinput would treat that as a touchscreen). Not built locally (Docker down): CI.
- **Android**: kind 7 → `pointerFollows`; a quick tap maps through letterbox, zoom and pan (`onPicture`), sends `sendMouseMove` then the click; new hint. Compiles; not run on a device.
- **To do (Mac session asked)**: Mac host sends `PointerFollowsTaps` (it already honours `MouseMove`); iOS handles `EXTENDER_EVENT_POINTER_FOLLOWS_TAPS` (its `default:` ignores it meanwhile) and does the same tap mapping. Changelog entry once iOS is in.

## Update — 2026-12-21 (Windows text-field keyboard confirmed; Mac reinstalled with the slim scroll bar)

- **Windows confirmed on SPECTRE (ab5ec54):** James's iPhone tap test "seems to work fine". UIA probe at 150%: Notepad is a Document with no ValuePattern, TextPattern yes, legacy state without 0x40, so the fallback counts it. Edge address bar, Start search and the Claude desktop prompt are Edits that aren't read-only. The Edge page body is a read-only Document and a toolbar button has no patterns, so neither counts. Word untested. Headless CLI DPI fix (c486dcb) untested on the PC.
- **Mac:** signed build of 5e4c2c3 (the Windows session's slim overlay scroll bar for all three hosts) installed in /Applications under the standing yes. Designated requirement matched; the previous app is backed up in `~/unisim-backups/`; it reopened fine.
- **Next (from the Windows session):** James wants a Remote control tap that clicks where the finger lands instead of acting as a trackpad. The Windows session will propose it before anyone builds.

## Update — 2026-12-21 (Windows text-field check: Notepad/Word fallback)

- `crates/focus-watch/src/windows.rs`: a Document with no ValuePattern (Windows 11 Notepad, Word, per the SPECTRE session's warning) now counts as a typing place when it has a TextPattern and its LegacyIAccessible state lacks STATE_SYSTEM_READONLY. Documents that do carry a ValuePattern (Edge/Chromium pages) still go by its read-only flag. Compiles for x86_64-pc-windows-msvc; not yet run on a real PC.
- `host-windows` headless CLI (`host.exe <addr>`, scripts only) now calls SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2) first, so its focus rects match the capture on SPECTRE's 150% screen. The GUI already got this from winit. Windows CI checks it.
- Next: SPECTRE pulls, rebuilds (`.\scripts\build-installer.ps1`), and James does the iPhone tap test on an unlocked PC: Notepad, Edge address bar, Word, then a toolbar or blank area (should not open the keyboard), and a read-only Edge page body (should not).

## Update — 2026-12-21 (Windows: the text-field keyboard build is installed; the iPhone check is still to do)

Asked by the Mac session. On SPECTRE at `f0d8d65`:
- `cargo test -p extender-focus-watch`: 4 pass, `a_watcher_starts_and_stops` included.
- `scripts/build-installer.ps1` built 0.4.9 again (no version bump, as with the earlier local builds); installed per-user, the installed exe is byte-identical to the build, running `--background` and listening on 0.0.0.0:9000.
- The GUI host is per-monitor DPI aware (winit sets it), so `GetCursorPos`, UI Automation rects and the DXGI capture all answer in physical pixels; the `screen = (0,0,cap_w,cap_h)` frame is right for the primary. The headless CLI (`extender-host-windows <addr>`) sets no DPI awareness, so at a scaling above 100% its focus rect would be off; scripts only, left alone.
- Not checked: the focus itself. The PC was locked, and while it is, UI Automation's focused element is the desktop pane (`#32769`, 1920x1200), so a local probe saw nothing for a test text box or Notepad. Untested still: Notepad (Windows 11 Notepad is a Document; it opens the keyboard only if its ValuePattern says not read-only, otherwise `read_only` is None and the Document branch says no), Word, Edge's address bar (Edit), and the iPhone keyboard and zoom themselves.

## Update — 2026-12-20 (Keyboard on a text-field tap: Windows, Linux and Android too)

James: "Yes do all" (after the Mac + iPhone version worked). Shipped on main, no protocol change (still v12):

- **`crates/focus-watch`** (`extender-focus-watch`, new): the platform-neutral `Watcher` (click decision, polling, `latest`/`latest_focused`/`clicked`/`take_keyboard_request`) moved out of host-macos, plus one query per OS: `macos.rs` (Accessibility, moved unchanged), `windows.rs` (UI Automation: Edit not read-only, or Document with a ValuePattern that says not read-only; frame only, no caret; 500 ms UIA timeouts), `linux.rs` (AT-SPI over zbus 4, already in the tree via AccessKit: a listener thread follows `StateChanged("focused")`, each poll asks the object for `GetExtents`, the EDITABLE state bit and the caret). `SCREENS_FOCUS_DEBUG=1` logs the Linux bus traffic.
- **Windows host**: `read_hello` returns the version; `serve_mirror` starts the watcher for a mirror (not extend) when `sends_focus`, tells it of left clicks (`GetCursorPos`), and `stream::run`, the only writer, sends `Focus`/`OpenKeyboard` at the top of its loop. CI passed (06de8ed); never run on a real Windows machine.
- **Linux host**: same shape (`ClientRequest.version`, `capture::pointer()` via X `QueryPointer`). Docker x11 tests pass (57). `scripts/test-linux-atspi.sh` runs the ignored `atspi_follows_a_focused_text_field` against a GTK entry in a container: passes (field in screen coordinates, caret read, click inside asks, click elsewhere doesn't). ⚠️ Only apps on the accessibility bus answer: GTK by default; Qt/Chromium/Electron only once a screen reader or the desktop's accessibility switch is on, which the host deliberately doesn't flip. No WM in the container, so the script focuses the window by hand.
- **Android**: JNI returns kind 6 for `OpenKeyboard` (Focus still skipped: no zoom on Android yet); Kotlin `FrameSink.onOpenKeyboard` bumps a counter and `RemoteControlLayer` calls `keyCatcher.show()` when the IME is down. Built (cargo-ndk needs `ANDROID_NDK_HOME=~/Library/Android/sdk/android-ndk-r27c`); **not installed**: no Android phone was connected.
- Mac rebuilt on the shared crate and reinstalled (backup of ed40011 in `~/unisim-backups/`).

## Update — 2026-12-20 (iPhone keyboard opens when a tap clicks into a Mac text field)

James: "Remote control, can clicking a text input field auto open osk". Shipped on main:

- **Protocol v12**: `Message::OpenKeyboard` (unit, appended, wire byte 6), sent only to v12+ clients (`protocol::sends_keyboard`). A v11 phone gets Focus but never this; a v12 phone on a v11 Mac simply never gets it. Plumbed through core (`StreamEvent::OpenKeyboard`), mobile-ffi (`EXTENDER_EVENT_OPEN_KEYBOARD = 6`, no data), android-jni (skipped, like Focus), protocol-wasm ("OpenKeyboard", ignored by `client.js`), the desktop client and the probe. `verify-wasm.mjs` expects 12.
- **Mac host** (`focus.rs`): `focused()` now returns the typing rect and, when the focused element's AXRole is AXTextField / AXTextArea / AXComboBox, its frame. The input thread tells the `Watcher` where each left click (or touch end) landed; the watcher polls every 80 ms for up to 1.2 s and asks for the keyboard when a text field has the focus and either contains the click (6 pt slack) or wasn't focused before it. So a toolbar click while a field keeps the focus does nothing. `serve_session` now takes the client's protocol version.
- **iPhone**: `Sink.onOpenKeyboard` sets `typing = true` in Remote control; the zoom to the field follows from the existing `followFocus`. The keyboard is not closed automatically when focus leaves a field.
- Not on Windows/Linux hosts or Android yet. Installed on the Mac (signed, backup of 939af5f in `~/unisim-backups/`) and iPhone JPM; **James confirmed it works** (2026-12-20).

## Update — 2026-12-20 (iPhone keyboard: Remote control zooms to the field being typed into)

James: "When I open the keyboard i would like the screen to focus on the input
field it will type into so that it doesn't go behind the osk".

- **Protocol v11:** `Message::Focus { x, y, w, h }` (u16, 1/65535ths of the
  frame, all zero = not known), appended last. A host sends it ONLY when the
  client's hello says v11+ (`protocol::sends_focus`): released clients end the
  stream on a message they can't decode. Core `StreamEvent::Focus`; mobile-ffi
  `EXTENDER_EVENT_FOCUS = 5` (data = 4 LE u16); wasm kind "Focus" (the browser
  ignores it); Android JNI skips it in Rust (its Kotlin knows kinds 0-4).
- **Mac host:** `src/focus.rs` reads the focused element's caret
  (AXSelectedTextRange + AXBoundsForRange), else its frame (if under 400 pt
  tall), on a `focus-watch` thread every 250 ms with a 0.25 s AX messaging
  timeout. `stream_to_client` writes a Focus when it changes (the one writer,
  so frames never interleave; its timeout is now 250 ms so a still screen
  still gets it). Mirror (Show its screen / Remote control) only.
- **iPhone:** `StreamView.followFocus` zooms Remote control so the field sits a
  third of the way down the space above the keyboard, about 22 pt per line
  (1.5× to 4×, never below the current zoom); moves again only when the caret
  leaves sight; the previous zoom comes back when the keyboard goes.
- The xcframework was rebuilt (it was from 2026-12-17). Debug build on iPhone
  JPM. **Not seen working:** the Accessibility query only answers in the
  signed, permitted Mac app: that build (`939af5f`) is installed on the Mac
  (2026-12-20); James to try it.
  Windows and Linux hosts don't send Focus yet; Android doesn't use it.
- The rustls `default_provider` deprecation warning is from `ae6d440`
  (another session's Cargo.lock security update), not this work.

## Update — 2026-12-20 (iPhone: picture comes back after the app is minimised)

James: "when I minimise and come back the screen is blank on remote control of
my Mac, I go back and reconnect and it's fine".

- **Cause:** iOS fails the AVSampleBufferDisplayLayer while the app is in the
  background; it then shows nothing until flushed, and after a flush only from a
  keyframe. A Mac sends no frames while its screen is still (ScreenCaptureKit),
  and the protocol has no "send a keyframe" message (adding one would break
  older hosts, which stop reading input on an unknown `Input`).
- **Fix (`apps/ios`):** `ContentView.resumeStream` reconnects quietly to the same
  computer when the app comes back from the background in Show its screen or
  Remote control (a new connection starts with a keyframe; a computer that has
  gone shows the failure screen with Try again). Second screen is left alone (a
  reconnect would recreate the Mac's virtual display). `VideoDecoder` flushes a
  failed layer and skips frames until the next keyframe, for every mode.
- Debug build installed on iPhone JPM; not yet tried by James. **Android** has
  the same shape (MediaCodec surface lost in the background) and is untouched.

## Update — 2026-12-19 (Desktop hosts in the iPhone look; suite chips, buttons, ticks, dropdowns; Stop remote access)

James: "review universal screens on desktop and mac and make it look and feel more
in keeping with the iPhone app"; "The buttons need stylising on the mac app. After
clicking enable remote access have a button to cancel it (I am stuck with code
open). Apply unisim style chips, dropdowns etc if suitable".

- **Shipped `6f93837` on main, no release (still 0.4.9).**
  - `crates/host-ui/src/look.rs` is the one look for all three hosts (the Mac's
    `ios_look` moved here): grouped grey page, white cards, grey capitals, row
    cards with painted line icons and hover, the phone's bar tokens
    (SuiteBar.swift: white / slate-900 bar, UNIVERSAL 9.5 bold tracked, Screens
    in accent text, painted chevron), per-OS fonts, `apply_style` for egui's own
    widgets (fields, menus, windows, selection).
  - The SDK controls drawn in egui, measured from `chipStyles.ts`,
    `buttonStyles.ts`, `toggleStyles.ts`: Orbit chips (20° lean, orange arc on the
    leading edge, 62% at rest, 82% hover, 100% chosen on an 8% face), buttons
    (Default / Primary / Quiet / Danger, 32px), the slanted Tick and Radio box,
    and a dropdown field with a list. `chip_row` keeps chips 4px apart.
  - Every shared panel uses them (sessions, viewer, remote, pairing, background,
    own PIN, account, knowledge base). Windows and Linux windows rebuilt in the
    Mac's layout; Windows opens light; its firewall fix is a card shown only
    while inbound looks blocked; Linux keeps its readiness checks as "This
    computer" and its menu is now "Settings" (was ⚙).
  - **Stop remote access** / **End remote session**: `web-bridge`
    `dial_room_stoppable` (polls a stop flag every 100 ms while waiting to pair,
    each loop in the session; `RoomEnd::Stopped`).
  - Follow-up commit: screen-reader names (`widget_info`) and an accent focus
    ring on every hand-drawn control; stop / end / disconnect are neutral (red
    only for Remove a display and Forget all paired devices, the suite rule);
    Linux Nearby is a plain list (it can't open another screen) and its
    readiness card comes first while uinput is missing; long dashes out of the
    host strings; the phones' PIN prompt names no fold at all (released 0.4.9
    hosts still say "More details").
  - Then (James): where a second screen sits is a quadrant, not chips:
    `look::side_picker`, the screen it sits against in the middle and a tile on
    each side (chosen = accent with a display). Used for the Mac's virtual
    displays ("Main screen", always a side) and "Be its second screen" ("Its
    screen"; clicking the chosen side again goes back to where it was). Seen in
    the viewer card; the Mac display list's copy needs a phone in second-screen
    mode to show.
  - KB (8 languages): **Advanced ▸ Remote access**, **Settings** on Linux.
    Phones' nearby-PIN prompt no longer names "More details": **iOS and
    Android need their next build**.
- **Checked:** Mac test copies under a throwaway HOME, screenshots light and dark
  (hero, code card, dropdowns, ticks, side chips, buttons, the remote card in its
  waiting state with Stop); host-ui (61), host-macos, web-bridge (stop while
  waiting and mid-session, against a stand-in relay and host), the opt-in
  `stop_against_the_real_relay` run once against the live relay (passes),
  knowledge test;
  Linux host in Docker (57 tests, live X); CI run 50533690259 green, **Windows
  compiles and its tests pass**.
- **Not checked:** the Windows and Linux windows on screen; hover / press /
  dropdown popups and keyboard focus driven by hand; the Disconnect chip with a
  live session.
- **Mac install:** a Developer ID build of `6f93837` is at
  `target/macos-stage/Universal Screens.app` (and `dist/UniversalScreens-0.4.9.dmg`,
  local, not notarised). Its designated requirement is identical to the installed
  app's (bundle id + team ZH9C5TS86A), which is what Screen Recording and
  Accessibility are keyed on. **Installed** in /Applications with James's yes
  (build of `5aa31a2`, 2026-12-20); earlier builds kept in `~/unisim-backups/`. ⚠️ A temp-dir worktree can't build: macOS refuses the
  proc-macro dylibs built under `/private/tmp` ("mis-aligned LINKEDIT"); build in
  the checkout when it is clean and on origin/main.
- Suite changelog `2026.12.19.18`.

## Update — 2026-12-17 (Windows: easy connect built here; "Easy connect was used" toast)

- **Easy connect compiles and tests on Windows** (`8101ca1`..`9031779`, the Mac
  could not cross-build `ring` / `openh264-sys2`): `extender-host-windows`
  builds debug and release (static CRT, as `build-installer.ps1`) with no new
  warnings; tests pass for host-windows, host-ui (58), transport and core.
  Nothing needed fixing.
- **New: the toast** (`crates/host-windows/src/notify.rs`), the Windows half of
  the Mac's notification. Each easy-connect arrival posts "Easy connect was
  used" through host-ui's `set_easy_connect_notifier`; a click calls
  `request_manage_paired()` and restores the window from the taskbar
  (`ShowWindow`/`SetForegroundWindow` on the HWND the GUI records each frame).
  Posted under AppUserModelID `UNISIM.UniversalScreens`, registered at start in
  `HKCU\Software\Classes\AppUserModelId\…` (DisplayName + IconUri) and by the
  installer's new `[Registry]` section (deleted on uninstall). The process keeps
  its default AUMID, so taskbar grouping and pinned shortcuts don't change.
- **Verified:** `cargo test -p extender-host-windows -- --ignored a_real_toast`
  posts a real toast: the notifier's `Setting` is Enabled, Windows keeps it in
  `History` under our AUMID and records `LastNotificationAddedTime`.
  ⚠️ **Not seen on screen** (another app's sticky notification sat in front)
  and **the click is untested**. The GUI was not launched: its saved
  `auto_connect` is true, so a `target\` exe would start serving on 0.0.0.0
  and raise a firewall prompt. A toast clicked from the notification centre
  after the host quits does nothing (no COM activator, by choice).
- Knowledge base, 8 languages: the Paired devices article says the computer
  tells you each time easy connect is used, with a notification on Mac and
  Windows; `knowledge.test.mjs` passes.
- **Still left:** the Linux build of the easy connect edits (Linux box), and the
  whole flow driven by hand on SPECTRE: pair with the code, answer Allow easy
  connect?, close the window (minimises), sign out/in (starts minimised from
  the Run key), reconnect without the code (window notice + toast, click it).

## Update — 2026-12-07 (local Windows build of main installed on SPECTRE)

- **Installed on SPECTRE:** a local build of `d630458` from
  `scripts/build-installer.ps1`, still labelled **0.4.9** (a 0.x test build,
  so no version bump; 0.5 would cross a minor and needs James's OK). It carries the two Windows-host
  changes made after the release: TCP keepalive (`58181eb`) and the Universal ID refresh
  token in Windows Credential Manager (`c9bebea`). The installed host exe is byte-identical
  to `target/x86_64-pc-windows-msvc/release`; the window opens and responds.
- ⚠️ `dist/UniversalScreens-Setup-0.4.9.exe` is this local build now, **not** the
  released installer (SHA256 `8D1A2C0E…CF08B`). Take the released one from
  the GitHub release or R2.
- **Not yet checked:** the keepalive drop and the credential-store sign-in
  end to end, and whether an existing sign-in survives the move to the
  credential store (it may ask you to sign in again). No release; no tag.

## Update — 2026-11-20 (0.4.9 released)

The 2026-11-19 entry below has the feature detail; this one is the release.

- **v0.4.9 is out on all three platforms** (tag on `6a3a7c5`; features
  `1f9890c`, plus another session's browser-client box marks + slate palette
  `11b482c`). Windows, macOS (Developer ID signed + notarised,
  `REQUIRE_SIGNING` on the tag) and Linux workflows green; the GitHub release
  has six assets and all three `.sha256` files matched the downloaded assets.
- **downloads.unisim.co.uk/universal-screens/** carries the three 0.4.9
  installers + `latest.json` (0.4.9) in R2 bucket `unisim-downloads`; fetched
  back live: HTTP 200, right content types, sha256 match; the listing shows only
  0.4.9. SHA-256: `Setup-0.4.9.exe` `e47ee9b3f79a3c601650e16a683e498d950ba47218c7e0e77cbac27045d4745f`,
  `0.4.9.dmg` `87a06b33a9e3f0f64018c607937e9fe371192a9dde01b963aa9bf5dea4af05c1`,
  `0.4.9-x86_64.AppImage` `a40724159681d8065485378f47390cd22d4c9c7832de5bf8cbf6ae7f37e5de1f`.
- Download page checksums swapped to 0.4.9 in opensource-portal `be54ed1`.
  Suite changelog `2026.11.20.69` (`universal-suite-changelog@f91bf09`).
- **Installed on SPECTRE:** the released 0.4.9 (Add/Remove Programs and the
  exe's FileVersion read 0.4.9; the window opens).
- ⚠️ **Not verified:**
  - `host-macos` has only compiled in CI and 0.4.9 is **not on the Mac yet**:
    nobody has seen a dropped Windows viewer take the virtual display with it,
    nor the Mac's Connected now list.
  - The Esc pill has not been seen drawn over a live picture (the GPU
    full-screen surface can't be screen-grabbed; James declined computer-use
    access to the Screens window). Connected now and the Disconnect buttons
    have not been seen on screen: unit tests only.
  - Known gaps, unchanged: a client that vanishes without closing (Wi-Fi off)
    on an idle display is noticed only once something changes on that display
    (TCP keepalive would close it); on Windows a socket shutdown doesn't wake a
    recv blocked on another thread until the peer closes (Screens clients
    always close). The Linux host has no Connected now.
- Next on the Mac: install 0.4.9 over 0.4.8 (first update since signing: do
  the Screen Recording and Accessibility grants survive?), then the checks
  above. They are listed in the suite backlog's "Things to test — Screens
  0.4.9" block.

## Update — 2026-11-19 (full screen + Esc reminder; second screen removed on disconnect; Connected now)

James set SPECTRE (Windows, 2880×1800 @150%) up as the Mac's second screen,
then asked for three things. All on main, **not released** (still 0.4.8):

- **Seen working first, on 0.4.8:** the PC as the Mac's second screen,
  2880×1800 at 150% (1920×1200 pt HiDPI), side right, picture end to end. It
  needed the Mac's Screen Recording grant removed and re-added *and* the app
  quit and reopened. The first re-grant alone still hung up before a picture,
  in mirror mode too.
- **Full screen option** (`crates/client/src/hint.rs`, client `--fullscreen`,
  panel tick box "Open full screen", `ViewerPrefs.fullscreen`): the viewer
  draws a pill, "Press Esc to exit full screen", whenever it goes full screen;
  "Press Esc to release the mouse and keyboard" on grab; "…again to exit full
  screen" on release while full screen. Rasterised on the CPU with `ab_glyph` +
  egui's Ubuntu Light (`epaint_default_fonts`, both already in the lockfile),
  blended top-centre through a second, alpha-blended pipeline. Its 3.5 s clock
  starts at the first picture. Verified: unit tests, a rendered PNG of the
  pill, and live against the Mac that `--fullscreen` opens borderless at
  0,0–2880×1800 and Esc returns it to a window. ⚠️ **Not seen on screen over
  the picture:** GDI `CopyFromScreen`/`PrintWindow` can't capture the wgpu
  full-screen surface (black, or a stale frame), and James declined
  computer-use access to the Screens window.
- **Mac removes the virtual display when its session ends** (`host.rs`
  `serve_session`), plus the fixes that let it notice: `gone` from the input
  thread (ScreenCaptureKit sends nothing on an idle display, so writes never
  failed), a 10 s video write timeout, socket shutdown before joining the input
  thread, and `protocol::decode_frame` so an unknown `Input` is skipped, not
  fatal. docs/SECOND-SCREEN.md has the detail.
- **Connected now** (`crates/host-ui/src/sessions.rs`): the Windows and Mac host
  windows list live sessions, each with Disconnect (shuts the socket). The
  viewer panel has its own Disconnect (kills the client). Linux not wired.
  ⚠️ On Windows a shutdown doesn't wake a recv blocked on another thread until
  the peer closes. Screens clients always close, but the first test took 120 s
  with a peer that never reacted.
- ⚠️ **`host-macos` is unverified:** it doesn't compile on Windows and
  `tests.yml` has no macOS job. Dispatch `macos-release.yml` (ad-hoc on a
  non-tag run) or build on the Mac, then check that a dropped Windows viewer
  takes the virtual display with it.
- Installed on SPECTRE as a local 0.4.8 build (no version bump: 0.x). Not yet
  on the Mac, which still runs the released 0.4.8 and keeps old displays.

## Update — 2026-11-18 (0.4.8 released: the first Developer ID signed, notarised Mac build)

- **v0.4.8 is out on all three platforms** (tag on `412733c`; Windows, macOS
  and Linux workflows green, six assets) and on `downloads.unisim.co.uk/universal-screens/`
  (three installers + `latest.json` 0.4.8, checksums verified against the
  release). It carries placement (`801ff91`), Nearby over a VPN (`062613b`),
  the Dock icon (`db42b91`), size/scaling + keep-awake (`7d49157`) and signing.
- **Signing** (`bd353d3`, `88b9c28`; docs `c6a3ab7`, read docs/MACOS-APP.md →
  Signing): Developer ID + hardened runtime + notarised + stapled DMG; tags set
  `REQUIRE_SIGNING=1`. Six repo secrets hold the cert (.p12 James exported from
  Keychain Access: Claude's sandbox may not export keys), its password, the
  identity name and the ASC key `V366TJ4SJ5`. The released DMG passes `spctl`
  as "Notarized Developer ID".
- ⚠️ Traps hit today: notarytool 403 until James accepted Apple's updated
  agreement (and ~5 more minutes after); the first .p12 held the "Apple
  Development" cert; GitHub's arm64 macOS runners repeatedly never picked the
  job up ("not acquired") — re-dispatch, it is not a signing failure.
- ⚠️ **Cert expires 1 Feb 2027**: renew, re-export, replace the two
  `MACOS_CERT_*` secrets before the next release after that.
- Download page (opensource-portal `6970f62`) drops the Mac right-click steps
  and shows 0.4.8 checksums. Changelog `2026.11.18.11`.
- **James's step after installing 0.4.8 on the Mac:** one last remove/re-add
  of Universal Screens under Screen & System Audio Recording and Accessibility
  (new signer), then `killall Dock` if the icon still looks big. Not yet
  watched: 0.4.8 installed on the Mac or the laptop.

## Update — 2026-11-18 (Mac Dock icon no longer oversized)

James saw Screens a size larger than every other app in the Dock and Cmd-Tab.
The committed `AppIcon.icns` was already right: `scripts/app-icon.mjs` insets
it on Apple's 824/1024 grid, it regenerates byte for byte, and it measures like
Calculator (824×824 at (100,100)). The running app was overriding it:
`gui.rs` passed the full-bleed `app-icon.png` to eframe's `with_icon`, and on
macOS eframe 0.29 sends that to `setApplicationIconImage`. Inside a `.app` it
now passes `IconData::default()` ("set nothing"; leaving it out would push
egui's logo instead). Tested with a throwaway bundle beside an unbundled run
(throwaway `HOME`, so the installed app's settings weren't touched): the bundled
build matches System Settings' size and takes the Dock tint, and the unbundled
build is oversized. Doc: `docs/MACOS-APP.md` § "The running app must not set
its own Dock icon". **Not released.** It ships with 0.4.8 (signing session).
James may need `killall Dock` after updating. The installed 0.4.3 also has the
pre-rebrand full-bleed `.icns`, so it's oversized either way until he updates.

## Update — 2026-11-18 (second-screen size, scaling and keep-awake)

James wanted to set the second screen's size (W×H) and scaling (150%, as in
Windows) from the app, and a stay-awake option because the laptop went black
after a minute or two. On main, **not released** (goes out in 0.4.8):
- **Protocol:** `HelloExtras { scale_percent }` is written after the
  `ClientHello` **in the same frame** (`write_hello` / `read_hello`). postcard's
  `from_bytes` ignores trailing bytes, so older hosts still read the hello (a
  test pins it); a hello without extras = 100%. Still v10. `core` gains
  `Session::connect_with`; `connect` (phones) is byte-for-byte unchanged.
- **Mac host:** above 100% the virtual display is **HiDPI** at client pixels ÷
  scale points (2880×1800 @150% → 1920×1200 pt, 3840×2400 px), captured at the
  client's pixel size. HiDPI works on macOS 27 when `maxPixels` = 2× the mode
  (probe, plus a live run: display 1120×630 pt / 2240×1260 px at 200%);
  M4-hidpi-deferred.md updated. Display reuse is keyed on scale too.
- **Client:** `--size WxH`, `--scale N` (default = the monitor's own scale
  factor, rounded to 25%), and keep-awake **by default**, `--allow-sleep` to
  opt out (`keep_awake.rs`: Windows `SetThreadExecutionState`, macOS
  `caffeinate -d -i -w <pid>`, Linux `systemd-inhibit`).
- **Panel:** Size (full / 75 / 67 / 50% with real pixels / custom W×H),
  Scaling (same as this screen / 100–300%), and an unticked "Let this screen
  turn off…" (house rule: tick boxes start unticked). Kept between launches
  under the `viewer` storage key (`ViewerPrefs`, also the side and address).
- **Not verified:** a picture end to end. In the local runs no frames arrived
  at 100% either (the iMac's screen looked asleep: not in the active display
  list), so streaming wasn't proven either way. ⚠️ The test runs left two
  "Mac" virtual displays (ids 9 and 10, temporary serials 0x0077/0x0078) in
  the online list after their processes had exited. They should go when the
  Mac wakes, or at logout.

## Update — 2026-11-18 (Nearby works with a VPN up)

James asked why the Mac's Nearby orbit didn't show the Windows laptop. Two
reasons. First, the orbit lists computers with the Screens **app** open; the
PowerShell client doesn't beacon. Second, with ProtonVPN up the OS routed the
multicast group into the tunnel (`route get 224.0.0.251` → `utun6`), so the
beacon went into the VPN and the default join listened there too. SPECTRE runs
ProtonVPN as well (the 2026-11-05 entry saw its beacon leave from 10.2.0.2).

`crates/discovery`: the listener now joins the group on every up,
non-loopback, non-link-local IPv4 interface (rescanned every 10 s), and the
beacon also sends from one socket per interface, pinned with
`IP_MULTICAST_IF` (socket2), every tick. Every such address is recorded as an
own source. New deps `if-addrs` and `socket2` were already in the tree via
mdns-sd. Live check on the Mac: the route-chosen source was 10.2.0.2, and a
beacon pinned to 192.168.4.20 reached a listener joined on Ethernet only.
Not yet seen end to end with both machines on the new build (needs 0.4.8).

## Update — 2026-11-18 (choose which side the second screen sits on)

James's laptop (SPECTRE) sat to the right of the Mac but came up on its left,
and he wanted to set the side from the app on either machine, not in System
Settings → Displays. Shipped on main, **not released** (goes out with 0.4.8,
which the signing session cuts):
- `Input::PlaceDisplay { side: DisplaySide }` appended to the protocol (still
  v10; wire index 11, pinned by a test). ⚠️ An older host stops reading input
  on it, so clients send it only on request.
- Mac host: `placement.rs` moves the virtual display with
  `CGConfigureDisplayOrigin` (edge to edge, centred, for the session),
  remembers the side per device in `display-sides.txt`, and reapplies it on
  create. Virtual displays panel: *Sits: Left / Right / Above / Below*. The
  input loop now reads the display's bounds per event.
- Client: `--side …` and arrow keys (not in control mode). Viewer panel:
  "As its second screen, this sits: where it was / left / right / above /
  below of it".
- Tested: unit tests (origin maths, store round trip, wire index); the real
  `place()` call on SPECTRE's live display (moved to the computed origin,
  then restored). Not tested live: the GUI buttons, arrow keys and `--side`
  end to end, because a second host process can't create a virtual display
  while the installed app holds one (shared serial `0x0001`; see
  SECOND-SCREEN.md). Check them after installing 0.4.8 on both machines.
  Windows/Linux builds: `tests.yml` on push.

## Update — 2026-11-18 (Windows as a Mac's second screen from the app; "stream ended" explained)

James ran the Windows client against the Mac: it connected, the Mac created the
virtual display, then **"stream ended"** and a black window. The Mac's headless
log (`open -a … --stdout f --stderr f --args 0.0.0.0:9000`, because the GUI only
puts errors in a status line it rarely draws) said:
`No shareable content available: … The user declined TCCs for application,
window, display capture`. The Screen Recording switch showed as **on**. An
ad-hoc-signed app gets a new code signature with every build, so an old grant
stops matching while the switch still shows on. Fix on the Mac: remove Universal
Screens from that list with −, add it back, restart. Claude may not change
privacy settings, so that is James's step.

Shipped (not in any release yet):
- `host-ui` `ViewerPanel` has a second button, **"Be its second screen"** (the
  client without `--mirror`, i.e. extend), beside "Show its screen".
- The **Windows host now has the panel** (it was Mac-only since `56994b3`), and
  clicking a Nearby computer fills it in instead of opening the phone pairing
  page in a browser.
- `extender-client`: a session that ends before any `StreamStart` now prints a
  `client error:` plus the Screen Recording hint, so the panel shows why
  instead of nothing.
- Installer readmes (Windows + Mac) describe both buttons and the stale-grant
  fix.

⚠️ Not built locally for Windows (openh264 needs a Windows C++ compiler); the
`tests.yml` Windows job builds it on push. Not yet run end to end: needs the
grant re-done on the Mac, then a release for the Windows app to carry the panel.
Worth doing later: Developer ID signing would keep grants across updates (the
Apple Developer account is already paid for, so the readme's "recurring cost"
reason is out of date).

## Update — 2026-11-18 (the Mac host showed its VPN address)

With ProtonVPN on, the Mac app showed **10.2.0.2:9000** (the `utun6` tunnel)
under More details and in its QR. Nothing on the LAN can reach that; the laptop
beside it needed **192.168.4.20** (Ethernet). The Mac's `best_lan_ip()` was
still the bare default-route trick, which a VPN owns. Windows (DHCP filter) and
Linux (interface-name filter) had already been fixed for the same reason.

`crates/host-macos/src/gui.rs` now lists interfaces with `if-addrs` (already in
the tree via `mdns-sd`) and keeps a private, non-link-local IPv4 on a real
interface, skipping `utun`/`ipsec`/`ppp`/`awdl`/`llw`/`bridge`/etc. The
default-route address still wins when it qualifies (so Wi-Fi vs Ethernet follows
the route); otherwise the first by name; the route trick is the last resort.
`pick_lan_ip` has four unit tests. Measured on the Mac with ProtonVPN up:
route = 10.2.0.2, chosen = 192.168.4.20.

**Not in any release** (newest tag `v0.4.6`); the installed app on the Mac is
still 0.4.3 and shows the VPN address until a new DMG is cut. Workaround: type
the Ethernet/Wi-Fi address by hand. Not re-run: the GUI itself with the new
binary (the address is formatted straight from `best_lan_ip()`).

## Update — 2026-11-10 (downloads.unisim.co.uk shows Screens' icon)

The `universal-screens/` folder in the `unisim-downloads` R2 bucket now has a
`.icon.png`: `crates/host-linux/assets/app-icon.png` (the rounded teal tile)
shrunk to 256 px with sharp. The downloads front page, the folder heading and
its Latest card show it; the installer rows keep the plain file mark (the
Worker's rule). It is the rounded tile rather than a render of
`own-icons/screens.svg` because that SVG is a full-bleed square, and the other
apps' icons on the site are rounded tiles. If the icon is redrawn, re-upload:
`wrangler r2 object put unisim-downloads/universal-screens/.icon.png --file <png> --content-type image/png --remote`
(run from `backoffice/downloads-site`).

## Update — 2026-11-05 (Nearby stopped listing this PC; QR styles are dealt at random)

Two things after 0.4.6 went out, so **neither is in any release yet** — the
newest tag is `v0.4.6` and both landed after it.

### A host was listing itself in Nearby (`9b5e221`)

James saw "SPECTRE" orbiting "This PC" on SPECTRE. One process, listing itself.

Self-filtering compared a beacon's source IP against `own_ip` — the address the
host shows in its UI, which on Windows is the first DHCP IPv4 the machine
reports. ⚠️ **That is not the address multicast leaves from.** A multi-homed
machine sends out of whichever interface wins the route, and the displayed one
frequently loses.

Measured, not assumed: SPECTRE has six IPv4 addresses; `best_lan_ip()` returns
10.229.171.35 (Wi-Fi, route metric 45) while a sniffer joined to the group on
every interface saw our own beacon arrive from **10.2.0.2, a ProtonVPN
adapter**. Any VPN, Hyper-V switch, WSL adapter or second NIC reproduces it.

The beacon sender is the only thing that can know, so it records it:
`connect()` on the multicast target makes the OS pick the route immediately and
bind the socket to the source it will really send from, which `local_addr()`
then reports. That goes into a set the listener checks, re-read every tick
because a VPN coming up moves the address under a running process.

⚠️ The wire format is deliberately untouched. Adding an id field is the obvious
fix and is wrong: the beacon is `USSCREENS\t{port}\t{name}` parsed with
`splitn(3)`, so any field after the name lands **inside** the name, and every
host already on the LAN would show the id as part of the machine's name.

⚠️ **Open, and bigger than this fix:** if the beacon is leaving by the VPN
adapter, it probably is not reaching the real LAN at all — so PC-to-PC
discovery may simply not work while a VPN is up. Nobody has looked yet.

### The QR is dealt a random style (`3be5887`, CI `420d9c3`)

James asked for a random style per code, the star among them. The styles are
Universal QR's presets (`packages/qr/src/design.ts` in universal-platform,
shared as `@unisim/qr`), which already has `randomPreset(exclude)`.

That package is TypeScript on `qr-code-styling` and cannot be reused from Rust,
so the values are copied into a new **`extender-qr`** crate — which also
collapses the three hosts' copies of the renderer (228/175/133 lines, drifting)
into one. Hosts keep only the egui wrapper.

⚠️ **The scannability guarantee does NOT travel with the values.** design.ts can
promise "a random one is always scannable" because it measured that against
`qr-code-styling` with `@zxing/library`. This is a different renderer and this
is the PAIRING code, so `extender-qr` decode-tests every style itself, across
three payload lengths, with and without the centre logo. On the first run **only
the square style decoded at all.** It caught three faults invisible by eye:

- Rounding each module independently turns a run of dark modules into separated
  lozenges; `qr-code-styling` rounds only corners between two LIGHT modules.
- The star was painted across the quiet zone. A quiet zone must be light — it is
  how a decoder finds the code's edge — and orange is a mid-tone.
- The logo was sized off the canvas rather than the code: identical for every
  square style, silently fatal for the one style that adds margin.

⚠️ **The decode gate was measuring with the wrong decoder, and it cost three
design decisions** (`73f797a`). The crate was first gated on `rqrr` — pure Rust,
strict, chosen for being strict. It binarises **globally**. The Android client
scans with `com.journeyapps:zxing-android-embedded` and iOS with
`AVCaptureMetadataOutput`, and both binarise **locally**, so rqrr represented
nothing this product ships. Orange sits at luma ~117, almost exactly between
black modules and white paper, so a global threshold reads a star background as
dark and kills the code; a local one never sees it.

Measured on identical renders with `rxing` (the Rust port of ZXing):

| | rqrr | ZXing |
|---|---|---|
| Star, star as the background | FAILS, every size | reads it |
| rounded finder eyes | FAILS | reads it |
| dot finder eyes | FAILS | reads it |

What rqrr had cost: Star was drawn as a white code with orange spikes rather
than as Universal QR draws it, and four presets had their finder eyes flattened
to square and written up as a "deliberate divergence" with a radius sweep to
justify it. All of it was rqrr's opinion. The tests use `rxing` now and rqrr is
gone. **A stricter decoder is not a safety margin when it is strict about the
wrong things.**

Star now matches the reference — the star IS the background, modules sit on the
orange, and the code covers the notches so only the points show. Checked by
driving Universal QR in a browser, selecting its Star preset and pulling the
canvas out of the page, not by argument.

One real constraint did survive: the centre mark is **0.20** of the code where
design.ts says 0.28, because design.ts pairs 0.28 with `hideBackgroundDots`
(which blanks modules under the mark) and this renderer has no such thing.
Swept against ZXing: 0.25 and 0.23 lost Star at the longest payload, 0.21 held,
0.20 leaves room.

Radial is still not offered (`frameShape: 'circle'` plus 'burst', neither
ported).

⚠️ `extender-qr` was missing from `tests.yml`'s shared-crate list, so its tests
ran **nowhere** — the trap that file's own header warns about. Fixed in
`420d9c3`; do the same for the next platform-independent crate.

**Verified:** of four consecutive launches, the three captured cleanly showed
Rounded, Sunset and Dots (the first was caught before its window existed); the QR sits behind an `is_none()` cache so a style lasts for the life of
a code rather than being re-dealt each frame. **Not verified:** host-macos and
host-linux do not compile on the Windows box (they want `apple_cf` /
`core_graphics`), so their edits are mechanically identical but unbuilt locally;
CI covers them.

## Update — 2026-11-05 (0.4.5 carries the icon; Nearby pauses where it is)

Two small things on top of the icon entry below.

**0.4.5 is built and installed on the Windows box** (`ceb0713`) — a version
bump only, so the new icon reaches an installed app. Verified on the real
install rather than on the build output: Add/Remove Programs shows 0.4.5, the
`.exe` reports FileVersion 0.4.5, the installed `app-icon.ico` is byte-identical
to the committed one, the Start Menu shortcut points its `IconLocation` at it,
and the running window shows the new mark in its header and in the middle of its
QR code. ⚠️ **No tag and no release**: the newest tag is still `v0.4.4`, so
macOS, Linux and downloads.unisim.co.uk are all on the old mark, and the suite
changelog entry for the icon is committed but deliberately **not pushed** (it
promises users something only the next release delivers).

**Nearby's orbit pauses in place on hover** (`c444a28`, `crates/host-ui`, so the
macOS host gets it too). The rotation was `if hovered { 0.0 } else { time * 0.35 }`
— which pauses the nodes at *angle zero*, so each one jumped to a fixed spot as
the pointer arrived and jumped again on the way out. It is an accumulated phase
now, in a pure `advance_orbit()` with four tests.

⚠️ The per-frame step is clamped to 0.1s of clock and that is load-bearing. A
pointer resting still over the orbit gives egui no reason to repaint, so no
frame runs and the stored timestamp goes stale; without the clamp the frame
where the pointer *leaves* would turn the ring by the whole paused interval in
one step. The same clamp covers a minimised window and a sleeping machine.

⚠️ Not verified on screen: this LAN has no other Universal Screens host, so the
Nearby ring draws its centre node alone here and there was nothing orbiting to
watch. The behaviour is proven by the tests — which all four fail against the
old rule, checked by putting it back — not by eye.

## Update — 2026-11-05 (the installed apps get their own icon: one picture, split)

**Screens no longer wears the suite mark on its installed apps** (`3f35a91`,
web surfaces `66bf782`; suite side `universal-platform@83475ed` + `@b8ddbcb`).
This closes the decision the entry below left open as James's call. He picked
**"H — one picture, split"**: a desk screen and a phone on teal with a single
orange disc drawn across both. Teal because no other UNI·SIM app uses it.

- `scripts/app-icon.mjs` is now the **only** source of the installed icons. One
  `node scripts/app-icon.mjs` writes the Windows/macOS/Linux host icons (window,
  taskbar, and the badge in the centre of the host's QR codes), `app-icon.ico`,
  `AppIcon.icns` on Apple's 824/1024 dock grid, the Android launcher set with
  its adaptive layers, and the opaque iOS catalogue image. `SVG_OUT=… node
  scripts/app-icon.mjs` also writes the 1024 square out for the suite's
  `app-marks/own-icons/screens.svg`.
- ⚠️ **Every `make-*.py` in `scripts/` still draws the August 2026
  laptop-and-phone artwork and will overwrite all of this if run.** Their
  banners, `build-installer.ps1`, `build-app-macos.sh` and both platform docs
  now point at `scripts/app-icon.mjs` instead — including the missing-icon error
  the entry below flagged as a leftover.
- **The disc is one circle clipped to two glass faces**, so the arc leaving the
  monitor and the arc arriving on the phone are the same curve. That is why the
  devices sit apart with a gap. The 68px gap and the disc radius of 300 are
  load-bearing and invisible in the numbers: at 48px the pair read as one blob
  below 32px, and at radius 290 the disc stops 2px short of the phone's glass
  and looks like a rendering fault. Judge a change here from a 512 → 32 → 16px
  raster, never from the parameters.
- **What is still the suite's mark:** `crates/host-windows/assets/installer-icon.ico`
  (an installer is not the app) and the phone clients' in-app masthead logo
  (`apps/android/.../drawable/app_icon.png`,
  `apps/ios/.../AppLogo.imageset/logo.png`). Those three files are still written
  by the suite's `desktop-icons.mjs Universal_Screens`, and it now writes
  **nothing else** for this app.
- The web surfaces take the new icon too (favicon, header, switcher, portal,
  marketing site) under James's 2026-11-03 rule. ⚠️ **Not yet visible
  anywhere:** the suite's `build.mjs` / `rasterise.mjs` were not run, so the
  flag and the SVG are inert. And **no release carries the new icon** — 0.4.4
  was tagged before it, and the builds take the committed assets, so the next
  release is the first download that shows it.
- **Verified:** `cargo test -p extender-host-windows qr` with the new icon
  embedded (`build.rs` re-stamped the `.exe`), all seven `.ico` frames with
  transparent corners, the `.icns` type codes + PNG payloads, the iOS image RGB
  with no alpha, the Android foreground layer transparent. **Not seen on a
  device:** the Mac Dock, a Linux desktop, or a real Android/iOS launcher.
- ⚠️ **Pre-existing and not fixed:** `installer-icon.ico` is stale — regenerating
  it from the new (2026-11-01) outline-globe suite master gives a washed-out
  pale seal instead of the dark sphere with latitude lines and stars the
  committed file shows, so the regeneration was reverted. The fix belongs in
  `installerHtml()` in the suite's `desktop-icons.mjs` and probably affects every
  app's installer icon. It is in the suite backlog.

## Update — 2026-11-04 (v0.4.3 and v0.4.4 released; the Mac had the Windows icon bug)

**Two releases in one evening, because the first one shipped the old icon on the
Mac.** `v0.4.3` was tagged off `da467fa` (18:09 UTC) and `v0.4.4` off `11ee696`
(19:58 UTC). Both ran Windows, macOS and Linux green, and each GitHub release
carries six assets — installer / DMG / AppImage plus a `.sha256` beside each.
The entry below this one says "no release cut"; that is no longer true.

- **The v0.4.3 tag deliberately includes other sessions' work from the same
  day:** the desktop client's `--pin` pairing (`15875d0`) and the Mac host's
  "Show another computer here" (`56994b3`). A release's notes here cannot be
  derived from one session's commits — read `git log <previous-tag>..HEAD`.
- **`macos-release.yml` had the exact bug `build-installer.ps1` had.** It ran
  `python3 scripts/make-mac-icns.py`, which redraws the artwork superseded on
  2026-08-27 — so **v0.4.3's DMG was released with the pre-rebrand icon.** Fixed
  in `142294e`: the "Install Pillow" and "Generate the app icon" steps are gone
  and the build uses the committed `crates/host-macos/assets/AppIcon.icns`
  (`build-app-macos.sh` already refused to package without it). The Windows
  workflow's now-dead Pillow step went in `da467fa`. **Linux was never
  affected** — `build-appimage.sh` copies the committed
  `crates/host-linux/assets/app-icon.png`. Lesson for the next one: fixing a
  generated-asset bug on one platform proves nothing about the other two; grep
  every build script and workflow for steps that *write* into `assets/`.
  ⚠️ `scripts/build-app-macos.sh`'s missing-file error still says
  "run: python3 scripts/make-mac-icns.py" — the superseded script. The file is
  committed, so that hint should point at the suite generator instead; left as
  a code change for whoever is next in that script.
- **v0.4.4 is the same app as v0.4.3** plus that icon fix, and the version bump
  itself. Nothing else changed between them.
- **downloads.unisim.co.uk lists Screens now**, following Universal PDF's
  pattern but flat: the R2 folder `universal-screens/` in the `unisim-downloads`
  bucket holds the three installers beside a `latest.json` (version, url, notes
  and a `files` array with each file's size and sha256), content type per
  platform and `no-cache` on the feed. The listing shows **only 0.4.4** — the
  `downloads-site` Worker's newest-version rule hides 0.4.3, which is still
  reachable by direct link. Updating that feed is part of cutting a release now;
  skip it and the site keeps advertising the previous version.
- **Open, and James's call:** Screens has no *own* desktop icon the way
  Universal PDF does (`ownNativeIcon` / `ownDesktopIcon` in the suite's
  `app-marks/marks.mjs`, drawn by the app's own `scripts/app-icon.mjs`). Four
  proposals were drawn and rendered 512 → 32 px on four grounds, A-on-teal
  recommended. **Nothing is committed** — the renders are scratch files. It sits
  in the suite backlog as a decision.

**Verified:** both releases green with six assets each; the macOS job's step
list no longer contains "Install Pillow" or "Generate the app icon"; the
committed `AppIcon.icns` is the orange screen-and-phone brand mark;
`universal-screens/latest.json` fetched cache-busted and reporting 0.4.4, with
`/universal-screens/` on the root listing. **0.4.4 installed on the Windows box
from the CI-built installer off the release** (not a local build): Add/Remove
Programs 0.4.4, exe FileVersion 0.4.4, headless on `127.0.0.1:9103` (protocol
v10), GUI window opened, and all three published `.sha256` files matched.
**Not driven:** the DMG opened on a Mac or the AppImage on a Linux desktop — so
the fixed Mac icon is proven as a committed file and a deleted build step, not
as a Dock icon — sign-in on the installed host, a machine-wide `/ALLUSERS`
install, and SmartScreen on a machine that has never seen the binary.

## Update — 2026-11-04 (desktop client takes `--pin`; PC → Mac mirror)

- **`extender-client --pin NNNN`** (`crates/client/src/main.rs`): the desktop
  client hard-coded `pin: 0`, so it could never pair with a host showing a PIN —
  which is every GUI host. Now `--pin` / `-p` takes 1–9999, the pairing is
  remembered (core's default store), and a "needs its PIN" failure prints the
  hint. Verified on the Mac against the Mac GUI host over the LAN: no PIN →
  NeedsCode + hint, wrong PIN → WrongCode (so the PIN reaches the host). A
  correct-PIN connect was NOT exercised (the PIN sits under "More details").
- **"Show another computer here"** (host-ui `viewer.rs`, `ViewerPanel`): a
  panel in the Mac window — address + PIN + "Show its screen" — that runs the
  bundled client with `--mirror` and shows the client's error (e.g. needs its
  PIN) when it fails. Clicking a computer under **Nearby** now fills the panel
  in; it used to open the phone pairing lander in a browser, a dead end on a
  desktop. Built, installed and seen in the window; the click-through was NOT
  driven (no Accessibility permission for osascript here). **Windows is not
  wired yet**: its Nearby click still opens the lander — a 3-line swap in
  `host-windows/src/gui.rs` (the installer's client is an optional component,
  and the panel says so if it's missing).
- **PC → Mac mirror** (James's ask): run the client bundled in the Mac app,
  `"/Applications/Universal Screens.app/Contents/Resources/extender-client" <PC-IP>:9000 --mirror --pin NNNN`,
  or use the browser via the PC host's Remote access code at `/screens/app/`.
  The native client has still never been run against a Windows host.
- Docs: README-macos.txt, README-installed.txt, WINDOWS-CLIENT.md, README's
  "Untested combos".
- **Deploy state:** pushed to main; James's Mac has `/Applications/Universal
  Screens.app` built from this commit (0.4.2, ad-hoc signed). No release cut.

## Update — 2026-11-04 (the Windows build quietly redrew the icon it was meant to embed)

**James asked for a build from current `main` installed over the 0.1.0 copy
(Aug 2026) on the Windows box.** Done twice: 0.4.2 (`bed4da5`), then 0.4.3
(`cda88e0`) after the fix below. Both are **local builds in `dist/` on that box
only — no tag and no GitHub release, so the latest release is still v0.4.1
(11 Oct 2026)** and none of this is user-visible yet.

**The regression, and why it hid** (`fa22b83`): `scripts/build-installer.ps1`
ran `scripts/make-win-ico.py` on *every* build, and that script redraws the old
laptop-and-phone artwork through `render_icon()` in `make-app-icon.py` — artwork
superseded on 2026-08-27 by the suite generator
(`backoffice/universal-platform/scripts/app-marks/desktop-icons.mjs
Universal_Screens`). So every Windows build overwrote the committed brand
`crates/host-windows/assets/app-icon.ico` and stamped the pre-rebrand drawing
into `extender-host-windows.exe`, both Start Menu shortcuts and Add/Remove
Programs. The 0.4.2 install carried it. Nothing failed and nothing was printed;
the only symptom was an icon, on a surface nobody re-checks after a version bump.

- **The fix is to refuse, not to regenerate.** `build-installer.ps1` now uses
  the committed `.ico` and throws if it is missing; `make-win-ico.py` carries
  the same SUPERSEDED banner as `make-app-icon.py`.
- **The lesson that generalises:** a generated asset that is *also committed*
  has two writers, and the build script is the one that wins silently. Either
  the generator is the only writer and the artefact is gitignored, or the
  artefact is committed and no build step may touch it. A build script writing
  into `assets/` is the smell.
- **Python and Pillow are no longer build prerequisites.**
  `docs/WINDOWS-INSTALLER.md` drops them, corrects the file table, and says to
  regenerate the mark with `desktop-icons.mjs`.

**Verified on this Windows 11 box (0.4.3):** Add/Remove Programs shows Universal
Screens 0.4.3, publisher Universal Simulation Ltd; `extender-host-windows.exe`
FileVersion 0.4.3; the installed `app-icon.ico` is byte-identical to the
committed brand one and the icon embedded in the `.exe` is the orange brand mark;
the host runs headless (`127.0.0.1:9101`, protocol v10, accepts a TCP
connection) and the GUI opens its "Universal Screens" window. Both installs were
silent per-user upgrades over the existing install, no UAC — the first time an
**upgrade** has been round-tripped at all, so the "not covered" line in
`docs/WINDOWS-INSTALLER.md` is updated.

**Not done:** no tag, no GitHub release, nothing published or uploaded. The
**Linux AppImage and macOS DMG were not rebuilt** — both are still 0.4.1
upstream — and **whether their build scripts revert the icon the same way was
not investigated.** The Windows script was not special, so that is the next
question. Sign-in was not driven on the installed host.

## Update — 2026-10-20 (sign-in BACK; the saved-computers file kept)

**Overrides the login-free entry below.** James, later on 2026-10-20: Screens
needs sign-in, "it's designed to be on multi devices". So `3e50e11` is undone
except for the file:

- **Sign-in and saved-machine sync restored exactly as before `3e50e11`**: web
  `src/account.js` (+ `account.test.mjs`, the bar's Sign in pill and dialog),
  Android `Account.kt` + `AccountUi.kt` (Advanced row, every
  `Account.remember/forget`), desktop `host-ui/src/account.rs` (profile-menu
  row + window, macOS and Windows) and `ureq`. Sync to `screens_saved_hosts`
  is opt-in as before. The "delete the leftover sign-in on start" code
  (`clearOldSignIn`, `clear_old_sign_in`) is GONE — it would sign people out.
- **The saved-computers file stays** (web under the saved list, Android under
  Advanced, below the Universal ID row). After opening a file, a signed-in
  device with sync on merges with the account, so the new computers reach the
  other devices.
- **Knowledge base, 8 languages:** `signing-in` and `email-code-sign-in` are
  back, the Universal ID bullet is back in "What leaves your network?", the 4
  sign-in sources are back, and `saved-computers-file` stays as an extra last
  article ("sync with your Universal ID, or move them as a file"). host-ui has
  a PIN-not-in-it test for each article. The hosted guide PDFs have no PDF for
  `saved-computers-file` until the portal's `kb-pdfs-adapter.mjs` is re-run.
- **Paperwork** back to sign-in + opt-in sync (PRIVACY.md, About texts,
  data-safety.json with email / account / user content), each now also naming
  the file.

## Update — 2026-10-20 (login-free: sign-in removed; saved computers as a file)

**Pushed straight to `main`. No release cut, the hosted browser client NOT
republished, nothing installed on a device.** James, 2026-10-20: "avoid logins
except where it really improves experience … introduce an export / import
function" (`Docs_UNI_SIM/login-free-plan.md`, Screens = **B**, desktop **A**).

- **Sign-in gone from all three.** Web `src/account.js` (+ its test, the bar's
  Sign in pill, the dialog and its CSS), Android `Account.kt` + `AccountUi.kt`
  (the Advanced row and every `Account.remember/forget`), desktop
  `host-ui/src/account.rs` (profile-menu row + window in the macOS and
  Windows hosts; Linux never had it) and host-ui's `ureq` dependency. Sign-in
  gated nothing else; the room relay (`room.js`, `remote.rs`) never used it.
  Each client deletes what the sign-in left on start: the web's three
  `universal-screens.session/sync-*` keys, Android's `unisim_suite` prefs
  file, the hosts' `<config>/UniversalScreens/session.json`
  (`clear_old_sign_in`). `screens_saved_hosts` (migration 0178) is now unused
  (0 rows on prod); dropping it is a platform-repo job.
- **Saved computers as a file** (web + Android; the hosts keep no list):
  "Save saved computers to a file" / "Open a file of saved computers" — on the
  web under the saved list (not on the hosted https copy, which has no saved
  list), on Android under Advanced (system save/open pickers). The suite
  transfer envelope written by hand (`product: screens`, `kind:
  saved-machines`, `schema: 1`, `data.machines[]` with the old sync's five
  fields), in `apps/web/src/savedFile.js` and `SavedFile.kt` — keep the two in
  step. Import validates every field, needs `host:port`, caps 200 machines /
  1 MB, refuses `encrypted`, merges by address (newer `last_connected` wins
  the labels; Android keeps its own pin/mode/hidden; a new row comes in with no
  PIN and no mode, so its first tap asks).
- **Knowledge base, all 8 languages:** `signing-in` and `email-code-sign-in`
  replaced by one `saved-computers-file` article; the Universal ID bullet left
  "What leaves your network?"; the 4 sign-in sources left `sources.md`. The
  hosted guide PDFs (portal, `kb-pdfs-adapter.mjs`) still have the old two
  until regenerated.
- **Paperwork:** PRIVACY.md, About texts (web, Android, hosts),
  `store-assets/data-safety.json` → no data collected, `PSL_ACM_NONE`.
- **Tests:** `node apps/web/saved-file.test.mjs` (new, in CI), Playwright run
  of the page (download, open, merge, wrong file), `./gradlew
  testDebugUnitTest` (new `src/test`, junit + real org.json) + `assembleDebug`,
  `cargo test -p extender-host-ui`, `cargo build -p extender-host-macos`. The
  Windows host was NOT compiled here (its build script needs Windows); its
  edit mirrors the macOS one, and CI's Windows job will compile it.

**Next:** republish the browser client (`scripts/publish-web-client.sh`), a
host release, and the next Android build (re-import data safety; Play App
access → no special access) to reach users.

## Update — 2026-10-12 (Android "Forget this computer"; mobile connect errors explained)

**Pushed straight to `main`. No release cut; nothing installed on a device.**

- **Android "Forget this computer"** in a saved row's ⋯ menu, shown only when
  the phone holds a pairing for that address. Confirms, then drops the pairing
  (`extender_core::forget_host` → `PairingStore::forget`, JNI
  `nativeForgetHost`) AND the PIN saved with the row, so the next connect asks
  for the code. The row stays; Delete removes it. Rows learn which addresses
  are paired from `nativePairedHosts`. The client now refiles a host under the
  address it answered at on every known reconnect (`rename` in `open_tunnel`),
  so a host whose IP changed is still found by its row.
- **Connect failures say why, in the reader's language** (Android + iOS). The
  core classifies every connect error (`ConnectProblem`, stable codes 1–11:
  bad address, unreachable, no answer, dropped, wrong code, host locked +
  seconds, needs the code, unknown host, older host, unsupported, other). The
  FFIs keep the last one per thread (`nativeLastConnectProblem` /
  `extender_last_connect_problem`), and `Messages.kt` / `ConnectMessages` (in
  `ExtenderSession.swift`) turn it into a sentence in the KB's eight
  languages. A connect with no code to a host that wants one now reports
  "needs the code", not "wrong code". The failure title + explanation are the
  only translated parts; the rest of both mobile UIs is still English.
- Verified: `cargo test` (core, transport, mobile-ffi, android-jni), clippy
  clean, `cargo ndk` for 3 ABIs, `./gradlew assembleDebug`, and an iOS
  simulator build. **Not seen on a device** — rebuild the `.so` / xcframework
  before testing (the old ones lack the new symbols; the Android menu just
  stays hidden with a stale `.so`).

## Update — 2026-10-11 (v0.4.1 released; browser client republished)

James approved the release. **Tag `v0.4.1`** (workspace version bump only, as
for v0.4.0). It carries the Linux host's user-count footer (`6371d7c`) and the
paired-devices names + f32 warning fixes (`b9843c5`). The macOS workflow was
dispatched on `main` first (run 38170430569, green) to prove the Mac host
compiles before tagging. The browser client with "Forget this computer" is
republished (opensource-portal `78badf0`, `BUILD.txt` @ `dd746f6`); the live
`/screens/app/` serves it. The entry below says it was not republished: that
is now out of date.

Release runs (all green): Linux 38170620800, macOS 38170620755, Windows
38170620748, Tests 38170620072. The release has the AppImage, DMG and
`Setup-0.4.1.exe`, each with `.sha256` (hashes re-checked against the
downloads), marked Latest. The portal's `/screens` "Verify your download" block
is on v0.4.1 (opensource-portal `ae97f59`).

## Update — 2026-10-11 (paired devices named; browser "Forget this computer"; float warnings; publish script for Windows)

**Pushed straight to `main`. No host release cut, and the hosted browser client
was NOT republished** (its copy at `/screens/app` is still `16375b0`).

- **Host paired list shows device names.** The v2 handshake remembers a device
  under its IP before its hello arrives; each host now calls
  `extender_host_ui::name_paired_device` after the hello, which relabels the
  key with the hello's device name (or the platform label; a browser, which
  sends neither, is "Web browser") via the new `PairingStore::rename` (keeps
  `paired_at`, reloads first so a Forget in the window is not undone). The
  Windows host's `read_hello` now returns the name too. `PeerAuth::key()` added.
- **Browser "Forget this computer"** in the session bar, shown only when the
  connected host's key is trusted (`pairing.forgetHost`/`isTrustedHost`). Drops
  that key (the v2 pin stays), disconnects, says so. "Forget" alone under
  560 px so the bar fits at 360 px. Verified in Chromium against the
  `e2ee_testbed` (PIN 1234): button shows after pairing, hosts list 1 → 0.
  **Android not done** — its pairing store lives in Rust core behind JNI with
  no forget call; it needs a core fn + JNI export + Kotlin menu + strings.
- **`float_literal_f32_fallback` warnings** (newer rustc in CI; 1.96 is
  silent) cleared with `_f32` suffixes in host-ui + both hosts' `gui.rs`;
  `clippy::result_large_err` allowed on web-bridge's `accept_negotiating`
  (tungstenite's callback type).
- **`scripts/publish-web-client.ps1`** (Windows twin; not run — no pwsh on the
  Mac). Both scripts now build with `--remap-path-prefix`, so the public WASM
  no longer embeds the builder's home folder (the live one, built on the
  Windows box, still does). Byte-identical publishes across machines are
  still impossible (wasm-opt/toolchain/path separators differ).

**Next:** cut a host tag for these + `6371d7c`; republish the browser client
(run the script, push the portal) to ship Forget this computer.

## Update — 2026-10-10 (v0.4.0 released; the four Remote access bugs fixed)

**Pushed straight to `main` here (`16375b0` fixes, `e674326` version, tag
`v0.4.0`) and in `backoffice/opensource-portal` (`03c2594` relay + copy,
`e972513` checksums).** Closes the "Host bugs found, not fixed" list below.

- **One Remote access panel for all three hosts:** `crates/host-ui/src/remote.rs`
  (`RemoteAccessPanel`). The dial thread sets it back to idle whenever the room
  ends, fails or expires, so a fresh code is offered with no restart.
  `web-bridge::dial_room_observed` adds an `on_paired` callback ("Connected")
  and `RoomEnd::{Unpaired, Ended}` (expired code vs finished session);
  `dial_room` keeps its signature.
- **Relay:** `src/rendezvous.js` re-arms its alarm by room state: 10 min while
  one peer waits (first join, or after a peer leaves), 12 h once paired, none
  when empty. Fixed server-side, so v0.3.0 hosts' sessions also stop dying at
  10 min. Verified live: a paired room joined at t=1 s was still relaying at
  712 s; an idle room closed `room expired` at 611 s. Beam's 13 e2e pass
  against it.
- **"Cast to a browser screen" removed** from the Windows/macOS hosts (it
  dialled a `/screens/receive` code; that page cannot show video). Remote
  access covers the same network too, and has **Copy link**
  (`/screens/app/?remote=CODE`). The phone apps' "Cast to a browser screen"
  (phone drives a receiver tab) is a different feature and is untouched.
- **Linux host has Remote access** (the same panel in its window). Verified in
  Docker (Xvfb, so X11 protocol only): the GUI drew, Enable gave a code, the
  hosted `/screens/app/` paired with the real PIN over SPAKE2, decoded H.264
  and showed the Linux host's screen; after disconnect the panel offered
  "Enable remote access again" and a second code worked too.
- **v0.4.0** carries SPAKE2 / handshake v2 (`3eb66e2`). All three release
  workflows and Tests green; the release has the DMG, `Setup-0.4.0.exe` and
  the AppImage, each with `.sha256`, marked Latest. A `workflow_dispatch` run
  of the macOS workflow on `main` was used to prove the macOS host compiles
  BEFORE tagging, since nothing on Windows can.

**Not verified:** the macOS and Windows panels on screen (compiled only; the
code is the shared panel the Linux run exercised); a real Linux desktop or
Wayland session; input injection on Linux (no `/dev/uinput` in a container).

## Update — 2026-10-09 (the browser client is served at /screens/app; the web pages' dead ends built)

**Pushed straight to `main` here and in `backoffice/opensource-portal`. No host
release.**

- **Browser client live** at `https://opensource.unisim.co.uk/screens/app/`.
  The portal has no build step, so it holds a BUILT copy made by
  `scripts/publish-web-client.sh` (wasm-pack `--release`, ~290 KB WASM,
  `verify-wasm`, copy, `BUILD.txt` with the commit). ⚠️ **Nothing republishes it
  automatically**: change `apps/web` or `crates/protocol-wasm` and the hosted copy
  is stale until someone runs the script and pushes the portal.
- **On https it is Remote-only** (`HOSTED` in `client.js`): the LAN path's `ws://`
  bridge is refused from an https page (and the portal CSP upgrades it), no
  released host runs that bridge, and polling `/peers` would trip Chrome's
  local-network prompt. The PIN field moves beside the code.
- **Verified** in Playwright (Chromium): the hosted page → the live relay →
  `extender-web-bridge --room` → `extender-host-windows 127.0.0.1:9100`
  (headless, so **PIN 0** — a real PIN was not exercised here): SPAKE2 pairing,
  "end-to-end encrypted" in the log, H.264 decoded and painted.
- **Portal side** (see its commit): `/screens/connect` has a code box (4 chars =
  drive a `/screens/receive` tab as trackpad/clicker; 6 = go to
  `/screens/app/?remote=`); `/screens#remote` is the section the hosts' Remote
  access panel points at; the hero and receiver section no longer need the phone
  app. ⚠️ The live `/screens/connect` had been the Worker's old inline trampoline,
  not `connect.html`, since `run_worker_first` landed (2026-08-28) — deleted.

**Host bugs found, not fixed (they need a release):**
- **Remote access is one code per host launch.** `remote_active` is set on
  "Enable remote access" and never cleared (host-windows / host-macos `gui.rs`),
  so after the session ends the panel keeps showing a dead code; only a restart
  gives a new one.
- **The room's 10-minute TTL caps a remote session.** The rendezvous alarm is
  armed when the first peer joins (the host), so the relay closes the session 10
  minutes after "Enable remote access", however long it has been in use.
- **"Cast to a browser screen" points at `/screens/receive`,** which cannot decode
  video. The receiver now says so when a host joins (it sees the `caps` signal),
  but the panel's instruction is still wrong.
- The Linux host has no Remote access at all.

## Update — 2026-09-29 (v0.3.0 released; knowledge base on iOS and the Windows host's menu)

**All pushed straight to `main`; v0.3.0 tagged and published.**

- **iOS knowledge base** (`fcc3a66`): Advanced ▸ Knowledge base, above About.
  `project.yml` adds `../web/knowledge` as a **folder reference** (bundle path
  `knowledge/<lang>.md`), so iOS reads the one shared copy. `KnowledgeView.swift`
  ports the parser from `knowledge.js` / `Knowledge.kt`: a sheet with a
  language menu (saved as `kb_language`), grouped article cards, and the
  article pushed on a NavigationStack. Seen in the simulator (iPhone 17 Pro,
  iOS 26.3): the list in English light and French dark, and articles in English
  light and German dark. Not yet on a phone. Debug builds take
  `-openKnowledgeBase list|<id>`, `-kb_language xx` and `-appearance dark` at
  launch (see `apps/ios/README.md`). ⚠️ The simulator build **does** link on
  Apple Silicon; the README's old "device builds only" note was wrong.
- **Windows host** (`29b4403`): Actions ▸ Advanced ▸ 📖 Knowledge base,
  mirroring macOS (same `KB_LANGUAGE_KEY`). ⚠️ **A local
  `cargo check --target x86_64-pc-windows-msvc` cannot get far on the Mac:**
  it dies in `ring`'s C build script (`'assert.h' file not found`: no MSVC SDK
  headers, and there is no `cargo-xwin` here) before it reaches any host code.
  The Tests workflow's Windows job is the real check. It compiled and passed on
  `2abad69` and `b505437`, and had already passed on `edcc65b`. So the host's
  user-count edit **had** been compiled by CI before today.
- **macOS host reader, looked at** (`2abad69`): debug-only
  `SCREENS_OPEN_KB=list|<id>` (+ `SCREENS_KB_LANGUAGE`) opens the reader at
  start. That run skips auto-start but leaves the saved `auto_connect` alone.
  Screenshotted with `screencapture -l <window id>`: dark English list, dark
  article, light German list. **Nothing broken.** The window fits the 440×720
  host and articles scroll. One nit: summaries and group headings use egui's
  `weak()` colour, which is faint in light mode.
- **v0.3.0** (`b505437`, tag `v0.3.0`): the version bump, then an annotated tag,
  the same way v0.2.0 was cut. All three release workflows and Tests passed. The
  release has the DMG, `Setup-0.3.0.exe` and the AppImage, each with a
  `.sha256`, and is marked Latest. The download page links to
  `releases/latest`, so it picks this up without changes. ⚠️ Its checksum
  example still names 0.1.0 files
  (`backoffice/opensource-portal/public/screens.html`, not this repo).
- **The `p_platform` builds:** built locally. `build-app-macos.sh` made a
  universal DMG and passed its guards, and the binary carries the `p_platform`
  body. `cargo ndk` built all three ABIs, then `assembleDebug` +
  `assembleRelease` (unsigned: there is no release signing config). The dex
  holds `"p_platform":"android"`, and the APK packs the eight KB articles. Not
  installed on any device.

**Left:** the iOS reader and the Android `p_platform` build still need a real
phone. The iOS app has no Universal ID sign-in, but the KB's "What does signing
in do?" article describes one. Android `versionName` is still 0.1.0 and is not
tied to the Rust version.

## Update — 2026-09-13 (wrong PINs are rate-limited on all three hosts)

**Pushed straight to `main`.** Closes the "Wrong PINs still aren't
rate-limited" item in the 2026-09-11 entry below.

- **One implementation:** `crates/transport/src/guard.rs` (`PinGuard`), used by
  the `serve_loop` of the macOS, Windows and Linux hosts. One guard per accept
  loop, so it is **per host, not per address** (the relay makes every peer look
  the same).
- **Policy:** the first 3 wrong PINs in a row are free. Each one after that
  locks the host for 1 s, doubling, up to 5 min. A right PIN resets the count,
  and so does an hour with no wrong PIN. While locked, new connections are
  closed **before** the handshake, so no PIN is tested. The host logs one
  line per lockout, not one per refused connection.
- **What counts as a guess:** the AEAD failure in `transport::accept`, marked
  `PinRejected` and tested with `transport::is_pin_rejection`. The hello
  check's "wrong pairing PIN" counts too. ⚠️ **That second one matters:** a
  plaintext peer never runs Noise, so without it the hello would be a free
  guessing channel beside the limited one. A peer that hangs up mid-handshake
  has tested nothing and is **not** counted, so nobody can lock the owner out
  without guessing.
- **Copy updated:** the PIN panel (host-ui), both 🔒 Security popups, and the
  what's-new snapshot. The hosts have no translations.
- **Verified here:** transport (31 tests, 10 of them the guard's) and host-ui
  pass; host-macos builds and passes clippy.
- **Not verified here:** host-windows (`ring` needs MSVC headers) and
  host-linux (no Linux target). The Tests workflow compiles and tests both on
  push. **Not run against a real client:** nobody has watched a phone get
  refused and then let back in.

## Update — 2026-09-11 ("Use my own PIN" — and the random PIN only ever had nine values on a Mac)

**Pushed through branch `own-pin` so CI could compile the Linux and Windows
hosts, which the Mac cannot (`x11rb`; `ring` wants MSVC), then merged to `main`.**
James set the Mac host up, walked away, and couldn't connect from his phone
because he didn't know the PIN. He asked for a "set PIN" option, **off by
default for security**.

**What shipped** — one implementation in `host-ui`, used by all three hosts:
`OwnPinEditor` (the panel), `parse_own_pin`, `startup_pin` and `OWN_PIN_KEY`.
macOS and Windows show it as **Actions ▸ 🔑 Use my own PIN**. Linux has no
Actions menu, so it's under **⚙**.

- **Off (the default):** a fresh PIN every time the host starts. ⚠️ **This is a
  behaviour change on macOS and Windows.** Both saved the random PIN as
  `pin_code` and reused it forever, so a PIN that had been seen or shared never
  stopped working. Old settings files still hold that key; nothing reads it now.
  Linux already made a new PIN on every start.
- **On:** the PIN you typed, saved as `own_pin` and used on every start. Saved
  phone connections already store the PIN (`ConnectionStore` on iOS and
  Android), so **no client change was needed**.
- `0000` is refused. `pin == 0` means "no pairing" on the wire, so saving it
  would switch the check off while the window said a PIN was set.
- **Regenerate PIN** turns your own PIN off. Otherwise the old one would come
  back at the next start.
- **Turning your own PIN off changes the PIN at once**, rather than leaving it
  working until the next start.
- The editor never shows the PIN digits, because the screen it's on may be
  being mirrored. The main window's click-to-reveal is still the one place
  that shows the PIN.

### ⚠️ `gen_pin` had 9 possible values on macOS and 90 on Windows

It was `1000 + subsec_nanos() % 9000`. macOS's clock ticks in microseconds, so
`subsec_nanos()` is always a multiple of 1,000. **100,000 draws on the Mac gave
exactly {1000, 2000, … 9000}**, and the PIN saved on this Mac was one of them. Windows ticks in
100 ns, which leaves 90 values. The PIN is the Noise pre-shared key, so the
encryption's whole secret could be guessed in seconds. It now comes from the OS
random number generator (`getrandom`, already in the lockfile via `transport`).
The Linux host's own clock-seeded copy is deleted, and Linux now uses the
shared one.

`gen_pin_is_four_digits_and_not_clock_quantised` fails on the old code: 2,000
draws must give more than 1,000 distinct PINs, and the old code gave 9.

### Not verified / left open

- **The panel has never been looked at.** The Mac's screen was locked all
  session (`CGSSessionScreenIsLocked=Yes`, and `screencapture` came back black).
  So this change is compiled and unit-tested, but nobody has seen it on screen.
- **Wrong PINs still aren't rate-limited.** A fixed PIN you chose, with no
  lockout, can be guessed online: there are only 10,000. The panel and the 🔒
  Security popup say so. A per-host backoff after failed handshakes is the
  obvious next step. A wrong PIN fails in `transport::accept` (AEAD), not at the
  hello check.
- The PIN reaches disk through eframe's own save: on exit, or every 30 s while
  the window is repainting. It does not save the moment you press the button.
- The Mac host running now is the pre-change build, still on its old saved PIN. **It was
  deliberately NOT relaunched:** James is away from the Mac, a relaunch would
  make a new PIN, and a rebuilt ad-hoc binary probably has to be granted Screen
  Recording again.

## Update — 2026-09-01 (the native clients wear the suite bar — and the first cut copied the wrong one)

**Shipped, pushed. Verified on the Nothing Phone AND in the iOS simulator
(iPhone 17 Pro), light and dark.** James: Screens is "missing the universal
navbar at the top as per the other apps".

### Why it was missing

Every other Universal app's mobile build is a **Capacitor webview of its React
site**, so it gets the bar from the SDK (`UniversalAppsNavBar.tsx`) for free.
Screens is the suite's **only hand-written native mobile client** — Kotlin/
Compose and SwiftUI — so there was nothing to inherit. Its **browser** client
already had one (`9a85a57`, hand-built as `.un-bar` in `apps/web/index.html`);
only the two native clients were bare.

### ⚠️ The first cut was wrong, and the mistake is worth keeping

It copied `apps/web/index.html`. **That is a DIFFERENT BAR.** The web one is
the open-source landing page's: a one-line "Universal Screens" in slate, a
"Universal Apps ↗" pill and a GitHub button. The bar the app must match — the
one sitting next to it on the home screen — is `UniversalAppsNavBar`:

| | web `.un-bar` | app bar (what to match) |
|---|---|---|
| identity | "Universal Screens", one line, slate | **two-line lockup**: `UNIVERSAL` eyebrow over `Screens` in the accent |
| after it | nothing | **switcher chevron** |
| right | "Universal Apps ↗" pill + GitHub | profile pill + **suite globe** |

James caught it from the screenshot. Both files now carry a ⚠️ naming the trap.
**If you touch these, compare against Universal PDF on a real device** — that is
how the second cut was measured (420dpi ⇒ 24dp mark, 26dp globe).

### What each piece is

- Eyebrow `UNIVERSAL`: 9px/700/0.09em in `BAR.muted`. ⚠️ **UNIVERSAL, not
  UNI SIM** — owner's correction, 2026-08-30. UNI·SIM is the company.
- Product word: 15px/600/-0.01em in **`claimAccent`**, which is `#c2410c` light
  and `#fb923c` dark. ⚠️ Not one value: #c2410c is 3.5:1 on the dark surface and
  fails AA. The rule inverts with the background.
- ⚠️ **The globe is the CHANGELOG**, not a link to the company. Established by
  tapping it in Universal PDF on the device — it opens the "Nouveautés" panel.
  A native panel means shipping a changelog reader, so both clients open
  `changelog.unisim.co.uk`. (That tap also confirmed this session's
  `2026.09.01.15` entry is live.)
- **The profile pill is a Universal ID** since 2026-09-17 — Screens has an
  account system now, hand-written per client (no SDK anywhere here): the bar's
  right cluster on the browser client, a row under Advanced on Android, and the
  profile menu on the desktop hosts. Login-only, email one-time code. Signing in
  is optional and changes nothing about connecting.
- Colours are the SUITE's (`barTheme.ts` BAR), deliberately NOT
  `MaterialTheme.colorScheme` / `Theme.swift`. The bar matches the bar in PDF,
  not the app it is bolted to. Both files say so.

### Where it is not drawn

`showSuiteBar = castCode == null && live == null` (Android) and the `chrome`
wrapper (iOS). ⚠️ Mirrors the web client's `body.in-session { display: none }`,
for the reason all three now give: a streaming session owns the whole viewport.
Those screens draw their own header and CastFlow takes over entirely.

### Landmines

⚠️ **The iOS project is XcodeGen.** A new `.swift` under `ScreenExtender/` is
NOT in the build until you run `xcodegen generate` in `apps/ios` — `sources` is
the folder, but the checked-in `.pbxproj` is generated. It added 4 lines here.
Asset-catalogue additions need no regeneration.

⚠️ Building iOS from a Bash tool call works:
`xcodebuild -project ScreenExtender.xcodeproj -scheme ScreenExtender
-destination 'platform=iOS Simulator,name=iPhone 17 Pro' -configuration Debug
CODE_SIGNING_ALLOWED=NO build`, then `simctl install/launch`. ⚠️ Take the app
from `ls -dt ~/Library/Developer/Xcode/DerivedData/ScreenExtender-*/Build/
Products/Debug-iphonesimulator/ScreenExtender.app | head -1` — there are two
DerivedData dirs for this project and the stale one installs an old build.

⚠️ `Modifier.weight` is a `RowScope`/`ColumnScope` extension. Importing
`androidx.compose.foundation.layout.weight` compiles to "Cannot access
'weight': it is internal" — do not add that import.

⚠️ Forcing the phone's theme to check both: `adb shell cmd uimode night yes|no`,
and **put it back to `auto`** afterwards.

## Update — 2026-09-01 (the Android launcher icon: three days stale AND in a white circle)

**Shipped, pushed.** `Universal_Screens` (this repo) and
`backoffice/universal-platform@c581d81`. James's report was "the icon isn't up
to date" on his Nothing Phone. It was three separate things.

### 1. The phone was running a build from 10 July

Predating both icon commits. Rebuilt from HEAD and installed.

⚠️ **`adb install -r` failed INSTALL_FAILED_UPDATE_INCOMPATIBLE** — the July APK
was signed with a different machine's debug keystore, so it had to be
uninstalled. Back up `shared_prefs/connections.xml` first (`run-as` works, the
build is debuggable) and restore it after; it is the saved-hosts list and the
only state the app keeps. `files/` and `databases/` hold nothing but
`profileInstalled`.

### 2. Every Screens raster was still the RETIRED DARK TILE

Not a design choice — a stale render. `desktop-icons.mjs` hardcoded the `brand`
colourway (navy tile `#0f172a`, orange mark) until
`universal-platform@390849f` on **2026-08-29** made `CANONICAL = 'orange'`
(gradient `#fe8c01`→`#e05504`, white mark). Screens' PNGs were written by
`3f6ee8d` on **2026-08-28** — one day earlier — so they were the last `brand`
artefacts in the suite. Regenerated: Windows/macOS/Linux, the Android drawable,
both iOS assets and the installer seal.

⚠️ The files got ~8x bigger (`app_icon.png` 14 KB → 114 KB). Expected: a flat
navy fill compresses to almost nothing and a gradient does not. Dimensions are
unchanged — checked, not assumed.

### 3. ⚠️ The launcher icon was never ADAPTIVE, so Android drew it in a white circle

The real find, and it long predates the colourway. `native-icons.mjs` probed
`android/app/src/main/res` only. **Screens' Gradle project is at
`apps/android/`**, so it was skipped for the entire Android block and reported
as *"no android/ directory"* — which reads like an app with no Android build.
With no `mipmap-anydpi-v26/`, every launcher since Android 8 falls back to
legacy handling: it shrinks the tile and mats it on white. Screenshotted beside
Universal PDF/QR/Family, which fill the mask edge to edge.

This is the SAME fault `findIosSet` carries a ⚠️ about for this same app. The
iOS half was fixed 2026-08-29 (`159d80e`, "iOS: the app builds again, and wears
the Orange tile"); the Android half was not. Now `findAndroidRes`.

`AndroidManifest.xml` moves `android:icon`/`android:roundIcon` to
`@mipmap/ic_launcher` / `@mipmap/ic_launcher_round`. **`@drawable/app_icon`
stays** — four `painterResource(R.drawable.app_icon)` call sites and
`portrait_capture.xml` draw it as in-app artwork; only the launcher entry moved.

⚠️ The generator's splash block is now gated on `hasLaunchTheme`, because
`splashThemeV31()` inherits `Theme.SplashScreen` from
`androidx.core:core-splashscreen` — which this app does not depend on. Ungated,
the icons land and the app stops compiling on resource linking.

### Verified on the device

Rebuilt, installed, launched: launcher entry is a full-bleed orange gradient
with the white mark, indistinguishable in treatment from PDF/QR/Family; app
starts with no crash and no `Resources$NotFound`; the saved host survived.
The generator is idempotent on the scaffolded apps — re-running for QR, PDF and
Family writes no Android file.

### Landmines for the next session

⚠️ **`./gradlew` fails with a bare `25.0.2` and nothing else.** The only JDK in
`java_home` here is 25 and Gradle 8.7 rejects it. Build with
`JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"`
(that JBR is 21). `adb` is not on PATH either —
`~/Library/Android/sdk/platform-tools/adb`.

⚠️ A regeneration run also rewrote `Universal_PDF`'s iOS icon by 356 bytes on a
196 KB file — cross-machine Chromium antialiasing drift, not a change. Reverted
rather than committed into a repo another session was working in.

## Update — 2026-08-30 (the About dialog keeps its head, and a tap no longer zooms iOS in)

**Shipped.** Two changes to `apps/web/index.html`, both in the browser client's
own CSS. Nothing in `src/`, `crates/` or the hosts was touched, and no test
reads `index.html`.

### 1. The About dialog was ONE scroll container, so its own title scrolled away

`#about-card` was a single box — `max-height: calc(100vh - 2rem); overflow-y:
auto` — with `#about-close` absolutely positioned *inside* it. So on any screen
shorter than the content, scrolling to read the Support section carried the
heading **and the ✕** off the top, and the only way to shut the dialog was to
scroll back up first.

It is now a flex column: `#about-head` (title + site link) is pinned, a new
`#about-body` is the only scroller, and the ✕ stays put because the card no
longer moves.

**Measured, before and after, against the pre-change file served side by side:**

| viewport | before: `#about-close` after scrolling to the bottom | after |
|---|---|---|
| 844×390 (phone landscape) | top **−189**, `elementFromPoint` → `null` | top **27**, → `button#about-close` |
| 320×568 | top **−151**, `elementFromPoint` → `null` | top **27**, → `button#about-close` |
| 390×844 | fits; no scroll either way | fits; no scroll either way |

So at **390×844 portrait this never bit** — the card is 647px of a 844px
viewport. It bit in landscape, on a small phone, and it would bite the moment
the About copy grows by a paragraph.

⚠️ **`100vh` was the wrong unit, not just a tight one.** It is the LARGE
viewport, which is taller than the window whenever mobile Safari's toolbars are
showing — i.e. most of the time. The card is now `min(100%, 100svh)`: `100%` is
the backdrop minus its padding, `100svh` is the small viewport, and the shorter
of the two is the one that fits.

The backdrop's padding also carries `env(safe-area-inset-*)` now, so the card
clears the Dynamic Island and the home indicator — the page asks for
`viewport-fit=cover`, so nothing else was reserving them.

**The z-index was already right** and needed nothing: `#about-backdrop` and
`#conn-overlay` were put on 1100 when the suite bar landed, and both are direct
children of `<body>`, siblings of the `position: sticky; z-index: 1000` bar, so
the two share the root stacking context and 1100 genuinely wins. Confirmed by
hit-test rather than by reading it.

### 2. Every field was 15px, which is one pixel short of not zooming iOS

`body` sets `font: 15px/1.5` and `.field input` is `font: inherit`, so **Bridge
host:port**, **PIN** and **Host code** all computed to 15px — under the 16px
floor at which iOS Safari zooms the page in on focus and never zooms back out.
A new `@media (pointer: coarse)` block floors `input`/`textarea`/`select` at
`max(16px, 1em)`. Measured: 16px at 390×844 with a coarse pointer, still 15px
at 1440×900, so the desktop's denser scale is untouched.

No `!important`, unlike the React apps in the suite: there is no utility layer
and no SDK control with an inline font-size on this page, and `:not()` takes the
specificity of its argument, so the eight attribute selectors already outrank
`.field input`.

⚠️ **NOT fixed with `maximum-scale=1` / `user-scalable=no`.** Pinch-zoom is an
accessibility feature; the meta stays `width=device-width, initial-scale=1,
viewport-fit=cover`.

### Test state (unchanged by this, and worth knowing)

- `room-caps.test.mjs` — **passes** (6/6).
- `secure.test.mjs` — **fails, and was already failing**:
  `TypeError: protocol.Handshake is not a constructor`, from a stale gitignored
  `apps/web/pkg/` that predates a WASM export. Rebuild `pkg/` to clear it.
- `room.test.mjs` — needs the rendezvous Worker (`npx wrangler dev --port 8788`
  in `opensource-portal`); not runnable standalone.
- None of the three loads `index.html`, so none of them covers the above. It was
  verified by driving the built page in Playwright at 390×844 with touch
  emulation and hit-testing with `document.elementFromPoint`.

## Update — 2026-08-30 (the browser client wears the suite bar and footer)

**Shipped.** `apps/web/index.html` — the browser client's landing page — now
carries the **Universal Apps bar** and the **suite footer**, so it reads as a
member of the suite rather than an unbranded tool page. Nothing else changed:
the connect flow, the session view and the connection overlay are untouched.

**Why it is hand-written, and what was tried first.** The suite already has a
NON-React rendering of this bar — `opensource-portal/public/suite-switcher.js`,
1,165 lines whose own header names Universal Screens as one of the three pages
it exists for. It could not be reused here, and the reason is the ORIGIN, not
React: its product rows default to `href="/<id>"`, its marks fall back to
`/images/apps/<id>.svg`, its changelog trigger loads `/unisim-icon.png`, and its
profile pill reads the `universal-suite-auth` cookie scoped to `.unisim.co.uk`.
Every one of those is a 404 or a dead link on the origin this page is actually
served from — plain `http://` on a LAN, from `serve.mjs` or the host, because a
browser blocks `ws://` from an `https://` page. Making it origin-aware means
editing the portal repo. Copying it here would make a THIRD copy of the bar, most
of it (session cookie, changelog fetch, profile panel) inert on a LAN.

So the bar is ~110 lines of CSS and markup in `index.html`, and **every value in
it is copied from a named SDK constant**, cited in the stylesheet, so the next
diff against the SDK is checkable rather than a matter of taste:
`UniversalBar.tsx` (the 4px strip, its gradient, its 2400ms pulse),
`barTheme.ts` `BAR.light` / `BAR.dark` (surface, border, text, muted, buttons),
`UniversalAppsNavBar.tsx` (`headerOuterStyle`, `headerInnerStyle`,
`mobileHeaderInnerStyle`, `productIdentityStyle`, `productNameStyle`,
`brandClaimStyle`, `brandClaimPctStyle`, `inlineRightClusterStyle`,
`stickyWrapperStyle`), and `brand.ts` `BRAND.orangeText`. The product mark is
the generated catalogue one (`app-marks/marks.mjs`), inlined.

⚠️ **What is deliberately NOT there.** The real bar's right cluster is a profile
pill and a changelog panel, and both need the SDK's Supabase session, which this
page has no client for and no cookie access to. A pill greeting nobody and a
panel that cannot fetch are dead controls, so neither shipped. The bar carries
the identity, the centred `100% Open Source & Free` claim (→ the GitHub org),
a **Universal Apps** pill (→ opensource.unisim.co.uk) and a **GitHub** button
(→ this repo). All five links in the chrome resolve; there are zero `<button>`s.
There is no suite-switcher dropdown either — a fourth copy of the app catalogue
is the thing that drifts, and one link to the portal reaches the same place.

**Three things that had to move with it:**
- `body` became a **column** (bar · card · footer). It was a centring ROW whose
  only child was the card; the card keeps `margin: 0 auto` and is still centred.
  `#session-view` swapped `height: 100%` for `flex: 1; min-height: 0`, and
  `body.in-session` hides both bits of chrome — measured, the session view still
  fills the viewport exactly (1440×900 and 390×664, stage unchanged).
- ⚠️ **`#about-backdrop` and `#conn-overlay` went from z-index 50/60 to 1100.**
  The SDK bar carries an inline `z-index: 1000`, so at 50 the About dialog would
  have dimmed the page while the navbar stayed lit on top of the backdrop —
  which reads as a rendering bug, not a layer mistake. 1100 is what the rest of
  the suite settled on. Verified with `elementFromPoint` over the bar.
- **No gap under the bar.** Measured: the head's bottom edge and the connect
  card's box top are both at y=63 — the 1px stroke is the only separator, and
  the card's 2rem padding is its own and predates the bar. Universal Converter,
  screenshotted beside it at the same widths, still has the dead ~16px band.

**Light first, dark as a second pass.** The light column is the design; the dark
block is `BAR.dark` verbatim, because this page honours `prefers-color-scheme`
and a hard-white bar over its dark body would look broken. The claim's `100%`
is `#c2410c` in light (5.18:1) and **`#fb923c` in dark** — orange-700 measures
3.45:1 on slate-900 and fails, so the rule inverts.

**Safe area:** the bar takes `padding-top: env(safe-area-inset-top)` onto itself
and paints its surface behind it, which is `stickyWrapperStyle`'s "-0 + inset"
case (there is no page wrapper here reserving the inset). ⚠️ Note the iOS and
Android apps are **fully native** (SwiftUI / Compose) and do not render this
page, so no native target was affected.

**Verified by looking, at 390×844 with touch emulation, at 1440×900, and at
360×760**, light and dark, against Universal Converter's live bar at the same
widths: same 4px strip, same 59px bar, same `#e2e8f0` stroke, same 15px/600
name, same centred claim, same 38px right-hand cluster, same 16px/20px insets.
The bar sticks on scroll, the footer lands on the viewport bottom, there is no
horizontal overflow at 360px, and `prefers-reduced-motion` stops the strip
pulsing (it never did before — the SDK's `UniversalBar` respects it).

**Tests:** `room-caps.test.mjs` and `verify-wasm.mjs` pass. `room.test.mjs`
needs the rendezvous Worker (`wrangler dev` in opensource-portal) and
`secure.test.mjs` fails on `protocol.Handshake is not a constructor` — the
gitignored `apps/web/pkg/` is from 2026-06-27 and predates that export, exactly
the stale-`pkg/` trap the README warns about. Neither loads `index.html`, so
neither is a regression here; rebuild `pkg/` with `wasm-pack` before trusting
`secure.test.mjs` again.

## Update — 2026-08-29 (a failed connection now plays a failure, on all three clients)

**Shipped.** James asked for the failure to be shown "full screen with an
animation that connection failed | Retry or Cancel". The full-screen surface
already existed (`fa83d51`); what was missing was the animation — a 0.35s scale
pop on a static glyph, which reads as an icon appearing, not as something
failing.

**The sequence, identical in intent on web, iOS and Android:** the badge lands
and **shakes its head**, the **cross draws itself stroke by stroke**, and one
**ring leaves the badge and dies** — a signal sent out that nothing answered.
About 0.9s, one-shot; the screen then holds until the user picks.

**Labels:** "Try again" → **Retry**. **"Back to home" stays** — James's call when
asked, because "Cancel" is already the *connecting* phase's button (abandon the
attempt in flight) and reusing it would give one word two jobs on one surface.

⚠️ **Found while verifying: `prefers-reduced-motion` has NEVER worked on this
overlay.** The rule was `#conn-mark { animation: none }` inside the media query,
but the states it needed to override are `#conn-mark.ok` / `.bad` — id **plus**
class, which outranks id alone, so the pop always played. It has been dead since
the overlay shipped and no one could have seen it by reading the file; it turned
up only because the reduced-motion run was *measured* and still showed a ±6px
shake. Match the specificity of what you are overriding. **The spinner is
deliberately left spinning** under Reduce Motion — it is the only signal the
attempt is still alive, and freezing it reads as a hang.

**Verified by measurement, not by eye** (`scripts/`-less, harness in the session
scratchpad): headless Chromium drives the *real* connect path — address
`127.0.0.1:9`, nothing listening, so the socket is genuinely refused — while a
`requestAnimationFrame` loop samples the badge transform, both strokes'
`stroke-dashoffset`, and the ring pseudo-element every frame. 13 assertions, all
passing: cross starts hidden and finishes drawn, draws gradually (25 distinct
offsets, not one step), badge travels both ways past ±3px, pops in from below
0.7 scale, ring expands past 1.6× and fades to 0, everything settles to x=0
scale=1 — and under `reducedMotion: "reduce"` no shake, cross already drawn, ring
`display:none`.

⚠️ **The first run reported "badge pops in from small — FAIL", and it was the
harness, not the code.** The sampler started after `waitForSelector`, by which
time the ~330ms pop was over. Start the watcher *before* the gesture. A short
animation is invisible to anything sampled after the fact.

**Build state:** iOS built and **installed on iPhone JPM** (launch refused — the
phone was locked; open it by hand). Android **compiles** (`assembleDebug`, APK
produced) but **no Android device is attached**, so its animation is reviewed and
type-checked, not seen. ⚠️ Note both SDKs are present on this Mac — Xcode 26.6
and `~/Library/Android/sdk` with a working `gradlew` — despite several handover
entries claiming otherwise.

## Update — 2026-08-29 (iOS verified on device: the About screen and the icon)

**No code change — this closes an open question.** The iOS client was rebuilt
from `159d80e` and installed on **iPhone JPM** (iPhone 15 Pro), and the owner
confirmed on the device: the **Orange gradient tile** on the home screen, and
**Advanced ▸ About this app**. Both had shipped unseen — the icon in `159d80e`,
the About screen in `5e3a85e` — so "iOS About is UNVERIFIED, it needs a Mac" is
now off the backlog. The full clicker path is exercised on device; the
**VideoToolbox decode path is still the unverified part**.

⚠️ **The README's xcframework staleness check cries wolf as written, and it cost
me a moment's doubt before it cost nothing.** Its prose says to suspect the
framework after "a `crates/` change", but the framework only compiles from the
**shared** crates. Today `crates/` had moved hours earlier while the framework
was from the previous day — and every commit in the gap was host-only
(`host-linux`, `host-macos`, `host-ui`, `host-windows`, icon assets). The shared
crates last moved 26 Aug, *before* the build, so nothing needed rebuilding and
the app reached the phone in two minutes rather than a Rust release build. The
README's own command is already scoped correctly (`crates/transport crates/core
crates/protocol`); the surrounding prose was the bug and is now corrected there.

Also worth keeping: `xcodegen generate` produced **no diff** against the
committed pbxproj, which is the cheap way to confirm `159d80e`'s regeneration
actually holds rather than assuming it.

## Update — 2026-08-29 (a connection attempt now says what happened, on all three clients)

**The complaint:** after tapping Connect it was too hard to see that the attempt
had *failed*. It was true on every client, for the same reason on each — the
verdict was a footnote next to the outcome it described:

- **Android / iOS** dropped straight back to the home screen and set `status =
  "connection failed"`, which renders as one line of small text *below* the saved
  hosts. A refused connection (wrong PIN, nothing listening) returns in
  milliseconds, so the whole attempt flashed past in a frame or two and the page
  simply looked like nothing had happened.
- **The browser client** was worse: it logged the error into the session log and
  then `disconnect()` returned to the connect view, taking the log with it. The
  only account of the failure was destroyed by the transition that followed it.

**What shipped:** one full-screen "connection status" surface per client, telling
the whole story of an attempt — **Connecting…** (a spinner; the logo breathes on
the phones) → **Connected** (a green tick, held ~1.1 s, then the mode's own UI —
the clicker's buttons, the trackpad, the stream) *or* **Connection failed** (a red
cross, what to check, and **Try again** / **Back to home**, which stays put until
the user picks).

- ⚠️ **The minimum on the spinner (1.2 s) is load-bearing, not decoration.** It is
  what makes a *fast* failure visible at all; without it the connecting screen and
  the verdict both flash past. Both timings are named constants at the top of each
  file (`MIN_CONNECTING_MS` / `minConnectingSeconds`, `CONNECTED_HOLD_MS` /
  `connectedHoldSeconds`).
- **"Connected" is an overlay, not a stage.** The mode's UI is composed
  underneath it (Compose `Box`, SwiftUI `ZStack`, a fixed-position div on the web)
  so a stream starts decoding on its first keyframe rather than 1.1 s late and
  mid-GOP. On the phones the overlay is a `Surface` / an opaque background
  precisely so it also swallows touches meant for the live UI beneath.
- **Retry repeats the same attempt** (same addr, mode, PIN, and remembered-mode
  flag) — no re-scan, no re-pick. Android/iOS keep `lastRememberMode` for it.
- **Files:** `apps/android/.../MainActivity.kt` (`ConnectPhase` replaces the old
  `connecting` boolean; `ConnectingScreen` → `ConnectionStatusScreen` +
  `StatusBadge`), `apps/ios/ScreenExtender/ContentView.swift` (the same shape),
  `apps/web/index.html` + `apps/web/src/client.js` (`#conn-overlay` and the
  `connBegin`/`connSucceed`/`connFail` trio).
- **Web extra:** a socket that opens and then closes seconds later is how a wrong
  PIN ends, so a close while the overlay is still narrating the attempt is
  reported as a failure ("…closed the connection — the PIN is the usual reason")
  rather than as a session that quietly ended. A close *after* the overlay has
  gone is still just the end of a session.

**Verified:** the browser client was driven end to end in headless Chromium
(Playwright) against a stub of the WASM shim — failure (nothing listening),
Cancel, retry, a socket that opens then closes, success, and a normal Disconnect
all land on the right screen and leave the page in the right state. **Android and
iOS are reviewed-not-compiled**: this container has no Android SDK (dl.google.com
is blocked by the egress proxy) and no Mac/Xcode, and CI builds neither app. Both
need `./gradlew assembleDebug` / an Xcode build before release.

## Update — 2026-08-28 (the Linux second screen, and the X server that could test it)

**Stage 2c: the phone is a second screen on Linux, not just a mirror.** That was
the last unbuilt row of the X11 column in `docs/LINUX-HOST.md` §3, and the column
is now complete. `crates/host-linux/src/vdisplay.rs` is the new module; §3c of
that doc is the full record. What to know before touching it:

### ⚠️ The mechanism this repo had written down for three revisions was wrong

Every earlier version of `LINUX-HOST.md` said the X11 equivalent of a virtual
display driver is an **`xrandr` VIRTUAL output**. It is not a usable one:
`xf86-video-intel` and the dummy driver offer spare outputs, but **`modesetting`
— the default driver on essentially every current desktop — exposes none at all**.
That route works on a minority of machines and silently mirrors on the rest,
which is the worst shape of feature: in the code, absent in practice, and
indistinguishable from the fallback without reading a log.

What shipped instead needs nothing from the driver: **`RRSetScreenSize` to grow
the root framebuffer, then `RRSetMonitor` to declare the new area a display.**
Toolkits and WMs enumerate monitors through exactly that call, so it is a real
display rather than a rectangle the host photographs. Capture is then the Stage
2a grab with an offset — which is why the whole stage is ~300 lines.

### ⚠️ Three things that will bite whoever edits this next

- **`RRSetMonitor` lifetime differs per server.** Measured: on Xvfb the monitor
  vanishes when its creating client disconnects; on a real Xorg it persists. The
  host therefore does *both* — an explicit `RRDeleteMonitor`, and it holds its own
  X connection for the session. Drop either and half the world's desktops keep a
  stale monitor after a crash.
- **The framebuffer is restored *conditionally*.** `Drop` shrinks back only if
  the desktop is still the size the host made it. Unconditional restore would
  undo a resolution change the *user* made mid-session — a bug that surfaces
  minutes later and never gets traced here.
- **`grab_area` clips the region to the root.** Asking X for pixels outside the
  drawable is a `BadMatch` that ends the stream; a desktop that shrinks under a
  live second screen should narrow the picture instead.

### ⚠️ Xvfb cannot test any of it — and every other X11 test is fine on Xvfb

Xvfb's RandR size range reports **`maximum == current`**, so `RRSetScreenSize` is
refused and no second screen can ever exist there. Nothing else in the crate
resizes anything, so this is invisible until you write the first test that does.

The answer is a **second X server**: `Xorg` with the `dummy` driver, which is a
real DDX (`minimum 64 x 64 … maximum 32767 x 32767`, resizes on request, offers
`DUMMY0..15`) and starts in a plain container with **no `--privileged`**. That is
worth remembering for any future X work here that looked untestable.

⚠️ **But the dummy driver must be 0.4.0+, and CI found that out the hard way.**
The first push went red: **Ubuntu 22.04 ships `xserver-xorg-video-dummy` 0.3.8**,
which has no RandR 1.2, so Xorg falls back to emulation — one output called
`default`, screen pinned at the configured `Virtual` size, `maximum == current`.
It starts and accepts connections and is no more resizable than Xvfb. Debian 12
(the local container) and Ubuntu 24.04 ship 0.4.0. So the second-screen phase is
its own **`ubuntu-24.04`** job; the main Linux job stays on 22.04 because
`linux-release.yml` pins it there for the AppImage's glibc floor. The script now
checks resizability *before* running anything and fails naming the installed
driver version — verified on both distros, in both directions.

New scripts, all committed:

- `scripts/xorg-dummy.conf` — ⚠️ its `VideoRam` must cover `Virtual` at 4 bytes
  per pixel, or Xorg exits with "no screens found", which reads like a missing
  driver rather than a number that is too small.
- `scripts/test-linux-x11.sh [all|xvfb|xorg]` — runs both servers in turn. **CI
  now calls this instead of its own inline `xvfb-run` line**, so the local run
  and the CI run cannot drift. Only the *server* is started under `sudo`; cargo
  stays as the invoking user, or a cached CI job silently full-rebuilds.
- `scripts/docker-test-linux.sh` / `.ps1` — run the above from a Mac or a Windows
  box. This is now the way to check the Linux host before pushing.

### Verified, and what is still not

**57 tests (was 44)**, run against both servers. Three are new and live: the
framebuffer grows by exactly the client's width and shrinks back on drop; the
monitor is listed and then deleted; a capture returns the *second screen's*
pixels, not the desktop's; and `stream::run` opens with a `StreamStart` at the
client's size rather than this desktop's — the one assertion that separates a
real second screen from the mirror this host used to send instead.

⚠️ The pixel test was **mutation-tested**: passing `0, 0` instead of the region's
`x, y` to `GetImage` — the one-line slip that would stream the user's own desktop
to a phone expecting an empty screen — fails it on the colour, as it should.

**Still needs a real Linux desktop**, and is unchanged by this work: whether a
*compositing* WM draws into an area with no CRTC behind it, how GNOME's and KDE's
display panels react to a monitor appearing mid-session, and everything §8
already lists (injection, the GUI, a real phone).

## Update — 2026-08-26 (the browser tab encrypts, and asks first whether it can)

**The browser leg is end-to-end encrypted to the host.** A tab runs the same
PIN-keyed Noise tunnel every native client has used since M10, in WASM, so
neither the LAN bridge nor the cloud relay (our own Worker) can read the
mirrored screen or the keystrokes going back. `docs/M10-transport-encryption.md`
→ Follow-ups is the full record; the parts to know before touching this code:

### The tunnel has no socket in it, and that was the whole blocker

`M10` said for months that "a browser can't run Noise on its own". It can — the
obstacle was that *our* tunnel was welded to a `TcpStream`. The handshake and
record layer now live in **`transport::session`** as byte-in / byte-out state
machines, `SecureStream` is rebuilt on top of them (one record layer, not one per
carrier), and the crate builds for `wasm32-unknown-unknown`.

⚠️ **`getrandom` needs its `js` feature** for any wasm build here, or `snow`'s
key generation refuses to compile with an error naming neither Noise nor the
browser. It is declared under a `cfg(target_arch = "wasm32")` block in
`crates/transport/Cargo.toml`, so native builds are untouched.

### ⚠️ Encryption is negotiated, and the two paths negotiate differently

The bridge ships **inside the host binary**; the web client updates the instant
it deploys. A tab that simply started encrypting would break every installed
host, so:

- **LAN** — the tab offers the `usscreens-e2ee.v1` WebSocket subprotocol
  (`E2EE_SUBPROTOCOL`); a bridge that can relay verbatim echoes it. Settled in
  the handshake: no timeout, no reconnect.
- **Room** — the tab's socket terminates at **Cloudflare**, not at the host, so
  no header it sends reaches the other end. `dial_room` announces `CAPS_SIGNAL`
  (`{"type":"caps","e2ee":true}`) on pairing; the room relays it verbatim and
  every older peer ignores an unknown `type`. Nothing heard in 1.5 s ⇒ plaintext.

Both bridge paths then choose per connection from the browser's **first binary
message**: the transport preamble ⇒ relay bytes verbatim, anything else ⇒ the
historical re-framing. `Relay` in `crates/web-bridge/src/lib.rs`.

⚠️ **Both public entry points must go through `accept_negotiating`.** When the
subprotocol answer lived in `proxy_browser` alone, `proxy_connection` silently
never offered encryption — a tab reaching it stayed plaintext for no visible
reason. A test caught it; reading the code did not.

⚠️ **The PIN keys the tunnel at `connect()`, not at `sendHello()`** — the
handshake starts when the socket opens, before any hello exists. Keying with one
PIN while announcing another fails as an *unreadable handshake*, so both
transports throw a plain error instead.

### What the browser does that the bridge used to

Once encrypted the bridge is a byte pipe, so the tab owns the framing: add the
4-byte LE length prefix on the way out (`protocol.frame`), re-assemble the
stream on the way in (`FrameReader`). ⚠️ Neither shows up in a small test — one
WS message usually carries one record carrying one message — until a 200 KB
keyframe arrives.

### Verifying it

`node apps/web/secure.test.mjs` spawns a **real bridge in front of the shipped
`transport::accept`** (`cargo run -p extender-web-bridge --example e2ee_testbed`)
and drives it through `src/secure.js` and the wasm-pack artifact over a real
WebSocket. It is the only test with the browser code in the chain.

⚠️ **Rebuild `apps/web/pkg/` first** after touching `crates/protocol-wasm` — the
test loads the built artifact, so a stale `pkg/` silently tests old bindings and
passes.

⚠️ **Node on Windows, two teardown traps** that turn a passing run into a broken
one: killing the child and calling `process.exit()` in the same tick aborts Node
inside libuv (every check prints PASS, then it crashes), and `shell: true` makes
the child a shell wrapping cargo, so `kill()` leaves the testbed running and
holding a port.

**Honest caveat:** a session against a host older than 2026-08-26 still relays in
the clear. The tab says which it got, and no UI claims encryption unconditionally.

---

## Update — 2026-08-25 (later) (Linux Stage 2a + 2b: the clicker sees the screen, then mirrors it)

`crates/host-linux` went from a clicker to a full X11 host in two steps, both
after the Stage 1 entry below.

**Stage 2a — capture and the window picker.** `capture.rs` (MIT-SHM preferred,
`GetImage` fallback, both pure Rust — `x11rb` speaks the protocol over the socket
so **nothing is linked**) and `winlist.rs` (EWMH). Slide previews, the deck scan
and the window picker.

⚠️ **SHM vs `GetImage` was decided by measuring AND cross-checking pixels**, not
by reputation: 0.93 ms vs 10.7 ms per frame at 1920×1080 on Xvfb — but the first
cut picked the fast path on speed alone and never diffed the two, which is how a
fast *wrong* frame ships looking like a fast right one.

**Stage 2b — the H.264 mirror.** `stream.rs` feeds `capture::grab_primary_bgra`
into openh264 at 30 fps, long side capped at 1280 px. `serve()` branches into it
for `MirrorPrimary` / `VirtualDisplay` when an X server exists.

✅ **The wire framing was extracted, not forked**: `split_annex_b`,
`encode_dims`, `pack_rows` and the downscale live in **`crates/h264`**, and
`host-windows/src/stream.rs` was moved onto it in the same change. The format is
the *client's* contract — two copies would eventually mean two answers.

⚠️ **Two fall-backs, two different reasons, both logged.** A mirror with **no X
server** (Wayland, headless) is served as a *clicker*; a **second-screen**
request is served as a *mirror* (no `xrandr` VIRTUAL output yet, but the desktop
is still worth sending).

⚠️ **Absolute pointer input is still ignored — that is parity, not a Linux gap.**
`MouseMove` / `Touch` / `Gesture` are dropped by the **Windows** host too;
remote control is relative motion on both.

⚠️ **The binary now links `libstdc++`** (openh264 is C++), measured against a
build of the previous commit in the same container. Nothing else changed on the
link line.

⚠️ **`nasm` + `build-essential` are now required to build this crate**, and
`docs/LINUX-APP.md` used to say the opposite. `linux-release.yml` installs both.

⚠️ **A capability sentence in the UI is a thing to grep when the capability
lands.** The host window said "input-only: screen mirroring does not work" —
true on Wayland, wrong on X11 the moment 2b shipped. It reads `capture::status()`
now. The same sweep found `LINUX-APP.md` still denying the window picker a day
after Stage 2a shipped.

**Verified in a container against a live X server, then mutation-tested:** 44
tests under `SCREENS_REQUIRE_X11=1`, including one that runs the real
`stream::run` over a loopback socket, decodes the H.264 with openh264 through the
*client's* own helpers, and asserts the picture is the colour the root window was
painted. Breaking the AVCC length endianness or feeding BGRA as RGBA both fail
it.

⚠️ **Still unrun on Linux:** uinput injection, the GUI window, a real phone
client, and capture on an actual compositing multi-monitor desktop. Xvfb is a
real X server, so framing and colour are genuinely proven; 30 fps of a real
desktop over Wi-Fi is not.

---

## Update — 2026-08-25 (Linux exists: a clicker host through uinput, and the two things a container cannot prove)

`docs/LINUX-HOST.md` is the scope the backlog asked for before anyone started,
and `crates/host-linux` is its Stage 1. **Input only** — clicker and trackpad.
No capture, no mirror, no window picker.

### ⚠️ uinput, not XTEST and not the portal — and it is why this was one session

XTEST is X11-only. The XDG `RemoteDesktop` portal is the sanctioned Wayland
route but needs a compositor that implements it and opens a consent dialog.
**uinput creates a virtual keyboard/mouse in the kernel, below the display
server** — X11, every Wayland compositor and the login screen all see an
ordinary USB device. One implementation instead of two, which is the entire
reason the control half of the app was cheap while capture is still a project.

The price is one permission, and it fails **silently**: `/dev/uinput` is
root-owned, so without the udev rule the app runs, the phone connects, the window
says "Connected" and nothing moves. `inject::uinput_status()` therefore checks it
when the window opens and shows the three fix commands — that check is the most
valuable 20 lines in the crate.

### ⚠️ The Linux keycodes are NOT the HID range plus an offset

`hid_to_windows_vk` gets away with `0x04 + n` because Windows VKs are the ASCII
uppercase values. Linux keycodes follow the QWERTY **rows** — `KEY_Q` is 16,
`KEY_A` is 30, `KEY_Z` is 44 — so the same arithmetic gives `KEY_S` for `b` and
compiles perfectly. The table is spelled out and a test asserts
`KEY_B != KEY_A + 1` so nobody "simplifies" it back.

### ⚠️ uinput sends scancodes, so typed text assumes US QWERTY

Windows has `KEYEVENTF_UNICODE` and macOS has `CGEventKeyboardSetUnicodeString`;
both take a *character*. uinput takes a key *position* and the compositor applies
the layout afterwards. So `Injector::text` spells ASCII out in US positions — on
AZERTY, `a` arrives as `q` — and non-ASCII cannot be sent at all. Fixing it
properly means XKB remapping (X11 only) or libei (Wayland only), i.e. giving up
the single implementation. The presenting keys (arrows, PageUp/PageDown, F5,
Escape, `b`/`w`/`.`) are positions, so the clicker is unaffected.

### ⚠️ No third `gui.rs` fork — deliberately

`host-windows/src/gui.rs` and `host-macos/src/gui.rs` are ~1,500 lines each and
already ~1,000 lines apart. Forking again would have tripled the cost of the
`host-ui` extraction that LINUX-HOST.md §6 argues for. This window implements the
connect flow and nothing else — no navbar, no changelog popup, no profile disc,
no orbit — and adopts `host-ui` when it lands. **The extraction was NOT done
here**: it edits `host-macos/gui.rs`, and there is no Mac on this box to compile
it, which is precisely how that crate went uncompiled for months.

### What the shell-outs became, and what they gave up

- **`nmcli`, not `netsh`.** Terse `-t -f` output parses under any locale (better
  than the Windows English-label scrape) but reading the **PSK goes through
  polkit** and usually fails non-interactively — so the Wi-Fi QR degrades to
  SSID-only far more often than on Windows. iwd/systemd-networkd give nothing.
- **The firewall module never changes anything.** Three front-ends, no UAC
  equivalent, and `pkexec` from a GUI with no polkit agent hangs rather than
  prompting. It detects ufw/firewalld and hands over the command.
  ⚠️ `ufw status` is root-only and *failing is not the same as "no firewall"* —
  hence the explicit `Unknown` state. `/etc/ufw/ufw.conf` is world-readable and
  answers the common "installed but off" case without root.

### Verified — and the line between what a container proves and what it cannot

Docker was the only Linux available (WSL here has just the `docker-desktop`
distro). In `rust:slim`:

- The crate **compiles and links**, eframe included — far stronger than the
  `cargo check --target x86_64-unknown-linux-gnu` that scoped it, which never
  invokes a linker.
- **27 unit tests pass**: the key map, the `nmcli`/`ufw` parsing, the connect URL.
- `scripts/build-appimage.sh` produced a 6.4 MB AppImage, and **the packaged
  binary starts, warns correctly that `/dev/uinput` is missing, listens and
  accepts a TCP connection**.
- `extender-host-windows` still passes its 24 tests — the workspace gained a
  member, nothing else moved.

⚠️ **NOT verified, and a container structurally cannot:** **injection itself**
(no `/dev/uinput`, no desktop to receive it) and **the GUI has never been drawn**.
That is `host-macos` before 2026-08-24 all over again. First job on a real Linux
desktop: install the udev rule, connect a phone, watch a slide move.

⚠️ **`linux-release.yml` is pinned to `ubuntu-22.04` on purpose.** An AppImage
links the build machine's glibc, which is forward- but not backward-compatible —
built on `ubuntu-latest` it refuses to start on anything older with a
`GLIBC_2.xx not found` error naming the symbol and not the cause. Moving that
image forward silently narrows the set of machines the app runs on.

⚠️ **AppImage, not Flatpak.** A Flatpak sandbox forces the portal path — no
uinput — removing the exact capability this host exists to provide.

**Nothing is published**, so the download page still says "coming soon" for
Linux; cutting a `v*` tag is what flips it, and no suite changelog entry was
added for that reason. Two items the scope names are still open: swapping
`web-bridge` off `native-tls` (which **is** OpenSSL on Linux, contradicting its
own Cargo.toml comment) to rustls, and the `host-ui` extraction.

`scripts/preview.sh` now launches the Linux host on Linux — it previously told
Linux users to run a PowerShell script.

---


**iOS: built, installed and RUN on an iPhone 15 Pro** the same day. The app
completed the handshake against the freshly built macOS host with no manual
step — it auto-connected:

```
client 192.168.4.39:50306 hello: 1920x1080, mode ControlOnly, platform Ios, device "iPhone"
```

⚠️ **The xcframework had to be rebuilt first, and this will recur.**
`apps/ios/libs/ExtenderMobile.xcframework` is **gitignored**, and the copy on
this Mac was built 27 June — six weeks *before* the Noise transport encryption
(`081c168`). A stale framework is worse than a missing one: it links, signs and
installs perfectly happily, then fails at the protocol. Rebuild both slices
(`aarch64-apple-ios`, `aarch64-apple-ios-sim`) and re-wrap after any `crates/`
change. Note the library is `libextender_mobile_ffi.a` — the documented command
said `libextender_mobile.a`, which just fails.

`apps/ios/README.md` claimed **"scaffold — not built … authored on Windows
without Xcode"**. Untrue since June; corrected, and the working device recipe
moved into it from this file.

## Update — 2026-08-24 (the macOS host finally compiled, and it ships)

**`crates/host-macos` had never been built on a Mac.** Several sessions edited it
blind — "Reviewed-not-compiled (no Mac here)" is in three entries below. It
compiles clean, zero warnings, first try.

**Shipped:** `scripts/make-mac-icns.py`, `scripts/build-app-macos.sh`,
`installer/README-macos.txt`, `docs/MACOS-APP.md`,
`.github/workflows/macos-release.yml`. `UniversalScreens-0.1.0.dmg` is attached
to the **v0.1.0** release and `opensource.unisim.co.uk/screens` now offers Mac
alongside Windows.

⚠️ **Three properties are load-bearing; the script guards two.**

- `MACOSX_DEPLOYMENT_TARGET=12.3`. The host calls ScreenCaptureKit (12.3+) but
  rustc stamps **11.0 on arm64 and 10.12 on x86_64** — measured with `vtool`.
  Unpinned, the app installs on macOS 11 and then fails to capture.
- **Universal binary.** A single-arch build packages happily and cannot run on
  an Intel Mac.
- **The ad-hoc signature.** macOS *refuses to exec* an unsigned arm64 binary —
  killed, not warned. It is what makes the app launch at all.

⚠️ **CI needs `macos-26`, NOT `macos-14`.** The client pulls wgpu → `apple-metal`,
whose Swift bridge uses `MTLResidencySet`, `MTLSamplerReductionMode`,
`MTLSamplerDescriptor.lodBias` and
`MTLFXTemporalScalerDescriptor.requiresSynchronousInitialization`. None exist in
the macos-14 SDK, so the Swift build dies before any of our code compiles. It
built locally only because this Mac has a far newer SDK. **Moving the image
backwards breaks it again for reasons that look nothing like the cause.**

⚠️ **macOS ships bash 3.2.** `mapfile` and other bash-4 builtins pass CI (bash 5)
and fail for anyone running the script locally. The build script avoids them.

**Navbar, both hosts, kept in sync:**

- The suite switcher offered **"Universal QR (soon)"** — live for months — and
  "More apps (soon)". It now lists the real "Geeky" siblings (DIY, USB Detector,
  Beam) with their catalogue blurbs, following Universal PDF's navbar. All paths
  checked for a 200 first.
- The heading said "Geek Apps"; the catalogue says **"Geeky"**.
- The "what's new" popup listed **features**, not changes. Real changelog entries
  now, plus a "See all" link — a desktop binary can't track the live feed the way
  the SDK's `ChangelogMenu` does, and nothing admitted that before.
- **Profile is an avatar disc**, not the word "Profile", matching `UserProfile`.
  Painted in code: the SDK's artwork is four SVGs and this binary has no SVG
  rasteriser.
- **`With ♥ from UNISIM.co.uk` is untouched.**

**Verified:** the CI-built DMG mounts, is universal + ad-hoc signed + minos 12.3,
and the app **run from the mounted DMG** both serves headless (accepts a TCP
connection, correctly rejects a plaintext client) and opens its GUI titled
"Universal Screens".

⚠️ **NOT verified:** the **Windows host is uncompiled** — no MSVC toolchain on
this Mac, and both navbar commits touched `host-windows/src/gui.rs`. **Build it
before trusting it.** Also unrun: the **x86_64 slice** (no Intel Mac) and
Gatekeeper on a machine that has never seen the app.

**Still "Coming soon" on the download page, honestly:** Linux has **no host crate
at all** — only a client — so it is a port (capture + input injection), not
packaging. Android and iOS have real Gradle/Xcode projects but publishing needs
James's store accounts and signing keys.

---

## Update — 2026-07-13 (discovery finished: mobile + web browsing, orbit graphic, cross-network Remote access)

Closed out the rest of the backlog's "discovery mode across all apps" item — the
mobile/web host-browsing, the orbit graphic, and the separate cross-network item —
in six merged PRs (#41–#46; all squash-merged, branches deleted, `main` clean).

- **#41 — hosts advertise DNS-SD (`_usscreens._tcp`).** The custom UDP beacon can't
  reach phones (iOS can't join a raw multicast group without a restricted Apple
  entitlement), so a serving host now *also* registers a standard mDNS service via
  `mdns-sd`. `crates/discovery`: `advertise_mdns(name, port) -> MdnsAd` (withdraws on
  `shutdown()`), `MDNS_SERVICE_TYPE`; live advertise→browse test. Both hosts register
  in `start()`, withdraw in `stop()`/`on_exit()` (macOS host gained the `on_exit` it
  was missing).
- **#42 — web client Nearby via the bridge.** A tab can't multicast, so
  `crates/web-bridge` browses DNS-SD (`start_mdns_browser`) and serves `GET /peers`
  (JSON, CORS-open); the WS upgrade honours `?host=ip:port` to retarget the proxy at a
  *discovered* host (undiscovered → refused). `apps/web` renders a portal-style
  **Nearby orbit** (this device centred, hosts orbiting), polling `/peers`. New
  `peers_endpoint` integration test runs the whole chain.
- **#43 — Android NSD.** `NearbyDiscovery.kt` (`NsdManager` browse + serial resolve
  queue) → a NEARBY section on the connect screen; tap → PIN prompt → mode picker.
  `assembleDebug` green.
- **#44 — iOS Bonjour.** `NearbyBrowser` in `ConnectView.swift` (`NWBrowser` +
  `NetService` resolve, query-only); same NEARBY section + PIN prompt; `_usscreens._tcp`
  added to `NSBonjourServices`. **Reviewed-not-compiled** (no Mac here).
- **#45 — orbit graphic on both desktop hosts.** The plain Nearby list became
  `nearby_orbit` (egui `Painter`): this machine centred (glyph + pulsing glow + dashed
  ring), each peer a node circling it, pausing on hover so it's clickable. **Ran the
  Windows host + screenshotted** with seeded peers to confirm. macOS mirror identical,
  reviewed-not-compiled.
- **#46 — cross-network Remote access.** Packages the M8 rendezvous as a first-class
  feature. Host "Remote access" panel: *Enable* mints a 6-char code (`gen_room_code`)
  and dials the room as **sender** (`dial_room`); web client "Remote (across networks)"
  joins by code as **receiver** (`RoomTransport`) to view/control, with a slower-than-LAN
  warning. Inverse of "cast to a browser". Web section eyeballed via headless Chrome.

**Verify:** `cargo test -p extender-discovery -p extender-web-bridge` green (incl. the
live mDNS + `/peers` end-to-end tests); `extender-host-windows` 24 tests; Android
`assembleDebug` green. **Left (all hardware-gated):** recompile the macOS host on a
Mac; two-machine LAN test; a phone browsing a real host; a real two-network Remote
session. Suite changelog `2026.07.13.7`. Doc: `docs/M9-lan-discovery.md` rewritten to
cover all three transports.

## Update — 2026-07-13 (desktop hosts: click the connection QR to enlarge it for scanning)

Small UX win on both GUI host apps (**Windows** `host-windows/src/gui.rs` + **macOS**
`host-macos/src/gui.rs`). The connection QR shown in the "Scan to connect" panel is
now **clickable** — tapping it pops the QR up as large as the window allows, centred
over a dimmed backdrop, so a phone can scan it from further back. A click anywhere
(or Escape) closes it.

- **New state** on `HostApp`: `qr_zoom: Option<egui::TextureId>` (the enlarged QR, or
  `None`) + `qr_zoom_armed: bool`. The `armed` flag skips the frame that *opened* the
  overlay, so the same click that opened it isn't also read as the closing click.
- **Windows** — the QR is drawn via a free `qr_clickable(ui, tex, size) -> bool`
  helper (a free fn, not a method, because the two combined/Wi-Fi QR sites render
  while `self.wifi` is borrowed — a `&mut self` method there is a borrow-conflict).
  Clicks are recorded into a `zoom_clicked` local and applied to `self.qr_zoom` after
  that borrow ends. All three QR render sites (combined+Wi-Fi, Wi-Fi-join, combined
  no-Wi-Fi) are clickable.
- **macOS** — the single QR site isn't inside the `wifi` borrow, so it uses a
  `qr_image(&mut self, …)` method directly. One render site.
- **The overlay** (`show_qr_overlay`, called last in `update()` so it's above all
  panels) is an `Area` at `Order::Foreground`, anchored centre. **Landmine fixed:** a
  *separate* Foreground backdrop layer can sort *above* the Area (the QR ended up
  behind the dim). Fix: dim the whole window by painting on the **Area's own layer**
  (`ui.ctx().layer_painter(ui.layer_id())`) *before* the card, so same-layer draw
  order puts the QR on top.
- **Verify:** `cargo build -p extender-host-windows` green (only the pre-existing
  `scaled` warning in `stream.rs`); ran the host and confirmed click-to-enlarge +
  correct layering + click/Esc to dismiss. **macOS not compiled here** (no macOS
  toolchain — `cargo check` bails on `core_graphics`/`screencapturekit` etc., not on
  `gui.rs`); it mirrors the Windows path and needs a `cargo build -p
  extender-host-macos` on a Mac to confirm.

## Update — 2026-07-13 (LAN discovery: shared crate + Windows host parity with macOS)

Started the backlog's "discovery mode across all apps" item by making the LAN
peer-discovery that already existed **only in the macOS host** a shared,
cross-platform foundation and wiring it into the **Windows host**.

- **New crate `crates/discovery` (`extender-discovery`).** The UDP multicast
  beacon + listener + wire format (`USSCREENS\t{port}\t{name}` on `224.0.0.251:9001`,
  2s beacon, 6s TTL) lifted out of `host-macos/src/discovery.rs` into a pure-`std`,
  UI-agnostic crate. It reports peer-set changes through an `on_change: Fn()`
  callback instead of poking egui, so any host can wrap it. Beacon/parse unit tests
  moved with it (3 tests, green).
- **macOS host** — `host-macos/src/discovery.rs` is now a thin egui adapter that
  delegates to `extender-discovery`, bridging `on_change` → `ctx.request_repaint()`.
  `gui.rs` is byte-identical (same `crate::discovery::{DiscoveredPeer, start_listener,
  start_beacon}` API). **Not recompiled here (no macOS toolchain)** — needs a
  `cargo build -p extender-host-macos` on a Mac to confirm, but it's a mechanical
  delegation mirroring the Windows adapter, which does compile.
- **Windows host** — added the same adapter (`host-windows/src/discovery.rs`,
  `mod discovery;`) and wired it into `gui.rs` exactly like macOS: an always-on
  listener started in `new()`, the beacon started/stopped alongside serving in
  `start()`/`stop()`, an `on_exit` that stops both threads, and a **"Nearby"**
  section (device icon · `name · ip:port` · **Connect**) rendered above *More
  details*. Connect opens the deep-link `connect_url` via `ctx.open_url`.
  `cargo build -p extender-host-windows` green (only the pre-existing `scaled`
  warning in `stream.rs`); host + discovery tests pass (22 + 3).

**Left / next (rest of the backlog item):**
- **Recompile + verify the macOS host** on a Mac, then verify discovery end-to-end
  with a Windows host + macOS host on the same LAN (two-machine test).
- **Mobile + web discovery UI** — the phones/web client don't yet browse for hosts
  (Android could use NSD/`_usscreens._udp`, iOS Bonjour/`NWBrowser`, web can't do raw
  multicast so it'd need the host to expose a list). Plus the "orbit graphic"
  (current device centre, peers orbiting, like the portal) is still to design.
- **Cross-network ("remote across two networks")** — separate item; needs the cloud
  rendezvous/relay (the existing "cast to a browser" dial-the-room bridge is the
  natural basis).

## Update — 2026-07-10 (mobile connect-screen UX — reorder modes, hide cast, device-name saved rows)

Three related UX fixes on the phone clients (Android Compose + iOS SwiftUI, at
parity). No native/Rust/SDK change. Files: `apps/android/.../MainActivity.kt`
+ `ConnectionStore.kt`; `apps/ios/ScreenExtender/{ConnectView,ContentView,ConnectionStore}.swift`.

- **Mode picker reordered** (`ModePickerScreen`). A phone acting as the receiver is
  unlikely to be a *Second screen*, so the picker now leads with the likely modes —
  **Clicker · Trackpad · Mirror · Remote control** — and tucks **Second screen**
  behind a collapsed **"More options"** row (Android) / **"More options"** disclosure
  (iOS). Any future unlikely mode joins that group.
- **Cast-to-browser moved off the main screen.** The "Cast to a browser screen"
  button + the "Point at the host's…" helper copy are gone from the primary connect
  screen (people just scan the host QR). The cast affordance now lives under
  **Advanced** as an **inline "Web code" text box + button beneath it** (no popup —
  the old `AlertDialog` / `.alert` was removed). The button stays disabled until a
  4–8 char code is typed. The scan / deep-link cast path is unchanged.
- **Saved-host first line = the device name, never the IP.** Rows used to show the
  IP on both lines when no hostname was known. Top line is now the custom name →
  else the host machine name → else a friendly OS fallback (`deviceFallback(os)`:
  "Windows device" / "Apple device" / "Linux device" / "iOS device" / "Android
  device" / "Saved host"). The IP (plus remembered mode) sits on the second line.
- **Verified (Android):** `gradlew assembleDebug` BUILD SUCCESSFUL; installed +
  driven on the **Medium_Phone_API_36.1 emulator** (the physical device `9d084305`
  was not attached this session — `adb devices` empty — so the emulator stood in).
  Screenshots confirmed: clean main screen (no cast button/helper), mode picker with
  the 4 primary modes + collapsed "More options", the Advanced "Web code" box above
  the cast button, and two saved rows ("Kyjams-iMac" / "Windows device" fallback,
  IPs only on line 2). **iOS is reviewed-not-compiled** (no Mac/Xcode here) — the
  Swift mirrors the Android changes 1:1.
  - Re-check on the device: `adb -s 9d084305 install -r
    apps/android/app/build/outputs/apk/debug/app-debug.apk` then launch
    `com.universalsim.extender/.MainActivity`.

## Update — 2026-07-03 (iOS cast-to-browser — M8c parity with Android)

The iOS app can now scan/enter a receiver code and drive a browser `/screens/receive`
tab, closing the gap where only Android supported the M8c "cast to a browser" flow.
Before this, iOS `parseConnectPayload` required a `host` param and silently rejected
the receiver's `?code=&role=sender` QR.

- **New files** (`apps/ios/ScreenExtender/`):
  - `InputTarget.swift` — protocol (`sendMouseMoveRelative`/`sendMouseButton`/
    `sendScroll`/`tapKey`) mirroring Android's `InputTarget`; `ExtenderSession`
    conforms for free (already had those signatures).
  - `RoomSession.swift` — the cast session over `URLSessionWebSocketTask`. Dials
    `wss://opensource.unisim.co.uk/screens/room?code=…&role=sender`, handles
    `waiting`/`paired`/`peer-left` on the main queue, pings every 20s, and serialises
    input to the shared JSON control protocol (`hello`/`move`/`btn`/`scroll`/`key`,
    per `opensource-portal/public/screens/control.js`). Conforms to `InputTarget`.
  - `CastFlow.swift` — `CastController` (owns the RoomSession), `CastFlow`
    (waiting → mode picker → drive), `CastModePicker`, lightweight `CastClickerView`.
    Trackpad mode **reuses the existing `TrackpadView`**.
- **Edits:** `TrackpadView` now drives `InputTarget` (shared native-host + cast);
  `ContentView` gained `parseRoomCode` + a `castCode` branch + deep-link routing;
  `ConnectView` gained a "Cast to a browser screen" button + manual code-entry alert
  + room-code routing from the scanner. `project.pbxproj` regenerated (XcodeGen;
  `sources` globs the folder, so `xcodegen generate` picks up new files).
- **Verified:** `xcodebuild` simulator build green; app launches + renders the new
  entry point; `unisimscreens://…&role=sender` deep link routes in. The **exact wire
  contract** (URL + all four control-frame shapes) was checked against the **live
  deployed worker** — pairing + verbatim relay confirmed (bools/numbers preserved).
- **Gap (same as Android M8c shipped with):** an in-app *live* pair wasn't confirmed
  end-to-end — that needed a Simulator "Open in app?" tap that required computer-use
  approval unavailable in the autonomous run. Everything up to the wire protocol is
  verified. **Ships with the next app build (no `wrangler deploy`).** On-device pass
  pending.
- **Shipped:** Universal_Screens PR (branch `ios-cast-to-browser`). Suite changelog
  entry `2026.07.03.1`.

## Update — 2026-07-02 (receiver pairing QR — branded with the Universal QR studio style)

The `/screens/receive` pairing QR now matches the **Universal QR studio** look
instead of a plain black-and-white code, per the user's request ("use the QR
generator app for the QR style with the unisim logo icon in the middle").

- **Where:** `opensource-portal` repo (the site Worker that owns
  `opensource.unisim.co.uk/*`), **not** this repo. File:
  `public/screens/receive.html`.
- **What:** swapped the vendored `qrcode-generator.js` for the **`qr-code-styling`**
  engine, mirroring `Universal_QR`'s `src/lib/qr.ts` `DEFAULT_CONFIG`: rounded
  orange (`#fe8c01`) modules on black, extra-rounded finder squares, dot
  corner-dots, error-correction `H` + `hideBackgroundDots` (so the centre logo
  never breaks scanning), and the **UNI·SIM globe mark** centred at 28%. The `.qr`
  panel became the studio's black rounded frame; `renderQR()` keeps one instance
  and calls `.update()`, so **New code** re-renders in place (no stacked canvases).
- **Vendored** `qr-code-styling.js` (standalone UMD browser build, from
  `Universal_QR/node_modules`) + `unisim-icon.png` into `public/screens/vendor/`.
  Note the icon is the 1080×1080 / 245 KB PNG; the studio itself inlines a 256×256
  `UNISIM_MARK` data-URI — swap to that if page weight matters.
- **Verified** by serving `public/` statically + headless render: styled 256×256
  canvas draws with the logo centred, no console errors, `.update()` path clean.
- **Shipped:** merged to `main` as **opensource-portal PR #12** (squash `46d0cb1`).
  Suite changelog entry `2026.07.02.2` pushed. **Not yet deployed** — needs a
  `wrangler deploy` from `opensource-portal` to reach the live site.

## Update — 2026-06-30 (M8 browser receiver — built M8a–M8d + M8g; M8e/M8f specced)

Answered the question *"can the website have a receiver page — open it in a
browser, it shows a QR / code, and an app connects **to** the browser?"* Yes —
but it's the **inverse** of M7 and needs one new piece of infra. Wrote
`docs/M8-browser-receiver.md` (planning, **no code shipped**).

- **The crux:** a browser tab **cannot be a LAN server** (no inbound socket), so
  "an app connects to the browser" can't be a direct LAN link the way the host's
  `:9000` listener is. Both peers must **dial out to a cloud rendezvous** and be
  **matched by the code** the receiver page shows.
- **Decision (rendezvous):** a **Cloudflare Durable Object** room keyed by the
  short code, on the existing `opensource-portal` Worker (it already owns
  `opensource.unisim.co.uk/*` + `/screens/connect`). Reachable by browser, Android
  (OkHttp), and the Rust host (`tungstenite`, already a `web-bridge` dep).
  *Fallback:* Supabase Realtime broadcast (precedent — Ergo `mobile-sig:{token}`).
- **Decision (transport):** hybrid, phased — **DO relay first** (reuses the whole
  `postcard` protocol + M7 WASM decode unchanged), **WebRTC as the later video/
  latency upgrade** (mirrors M7's "WebSocket now, WebRTC = M7g"). Control-only
  modes ride the relay; live video negotiates WebRTC via the same room.
- **"User chooses the role":** protocol is already direction-agnostic
  (`ClientHello.capture_mode`), so the receiver shows the app's mode rows after
  pairing and the choice sets who-is-host. Phasing: **M8c** control-only relay
  (first win, no WebRTC/capture) → **M8d** desktop→browser viewer (host dials the
  room, highest reuse) → **M8e** WebRTC media → **M8f** phone self-capture
  (MediaProjection/ReplayKit — net-new, last).
- **M8a SHIPPED** (gate done). `RendezvousRoom` Durable Object in the
  **`opensource-portal` repo** (where the site Worker lives — *not* this repo):
  `src/rendezvous.js` (one DO per code, ≤2 hibernatable WebSockets, verbatim relay,
  10-min alarm TTL), `/screens/room` route + `RENDEZVOUS` binding + `v1` migration,
  two-tab demo `public/screens/room-spike.html`. Verified 9/9 against `wrangler dev`;
  `deploy --dry-run` clean. **Merged (opensource-portal PR #6), NOT deployed** — the
  live site is untouched until someone runs `wrangler deploy`.
- **M8b SHIPPED** (receiver page + QR). In `opensource-portal` (PR #7): static
  `public/screens/receive.html` (mints a 4-char code, renders it + a QR, joins the
  room as `role=receiver`, shows waiting→connected→peer-left), the `code`/`role`
  deep-link branch added to **`public/screens/connect.html`**, and a vendored MIT QR
  lib (`public/screens/vendor/qrcode-generator.js`, no build step). Verified against
  `wrangler dev`. **Not deployed.**
  - **Routing gotcha (write this down):** the Worker's `serveScreensConnect()` is
    *dead* for `/screens/connect` — Cloudflare serves the matching **static asset**
    (`connect.html`) before the Worker runs (assets-first default). So the live
    connect page is the static file; the Worker route never fires. That's why the
    code handling went into `connect.html`, and `src/worker.js` was untouched in M8b.
- **M8c SHIPPED** (control round-trip — first real end-to-end win). The browser
  receiver is now a *remote-controlled screen* and the phone drives it.
  - *Wire format:* a small **JSON control protocol** keyed by `t`
    (`move`/`click`/`btn`/`scroll`/`key`/`hello`), NOT the binary `postcard` `Input`
    enum (that needs the WASM shim + FFI — saved for the video path M8d/M8e).
  - *Browser* (`opensource-portal` PR #8): `control.js` (pure `applyControl` reducer
    + `control.test.mjs`, 17 cases), `receive.html` control stage, `control-sender.html`
    (browser sender / another-browser remote). Verified via a live relay-through-the-DO
    round-trip + reducer unit tests.
  - *Android* (PR #23): `InputTarget` interface (`ExtenderSession` + new `RoomSession`
    implement it); `RoomSession` = OkHttp WS → control JSON; `CastFlow` reuses the
    existing `TrackpadScreen` + a `CastClickerScreen`; "Cast to a browser" button +
    `?code=` deep-link/scan routing. **`compileDebugKotlin` green** (Gradle 8.7 / JBR
    21). Needs an **on-device pass** + the Worker **deployed** to confirm the live link.
    Build with `JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
    ANDROID_HOME=~/Library/Android/sdk ./gradlew :app:compileDebugKotlin`.
- **M8d SHIPPED** (transport) + **M8g SHIPPED** (marketing).
  - *M8d* (Universal_Screens PR #25): desktop → browser viewer over the cloud.
    `crates/web-bridge::dial_room()` (the bridge inside out — host dials
    `wss://…/screens/room?code=…&role=sender`, waits `paired`, bridges to local
    `serve()`; `native-tls` for wss; `--room CODE` CLI). `apps/web/src/room.js`
    `RoomTransport` (M7 Transport adapted to the room; decode injected, WASM-free).
    Verified: `cargo test -p extender-web-bridge` (7 green incl. a `dial_room`
    fake-room↔fake-host test) + a `RoomTransport` Node test vs the real DO. **Live
    wss + host capture + real-stream decode need an on-hardware pass.**
  - *M8g* (opensource-portal PR #9): "Use this screen as a receiver" hero CTA +
    section on `/screens` → `/screens/receive`.
- **Deploy state:** the portal Worker is **DEPLOYED + verified live** (2026-07-01,
  version `f9d36b67`) — `/screens/turn` (M8e), the M8g receiver CTA on `/screens`,
  and `/screens/{receive,webrtc-spike,control.js}` all confirmed 200/correct on
  `opensource.unisim.co.uk`. The `RendezvousRoom` DO went out in the user's earlier
  (2026-06-30) deploy; M8c cast control confirmed on-device then. M8d's `dial_room`
  is a **host/CLI binary** (not the site) — it ships with a host build, not a
  `wrangler deploy`. *(Pre-existing unpushed commits sit in the sibling
  `Docs_UNI_SIM` repo — untouched this session, not mine to ship.)*
- **M8d host-GUI entry SHIPPED** (PR #28): a "Cast to a browser screen" field in
  both host GUIs (`crates/host-macos` + `crates/host-windows`) spawns `dial_room` on
  a thread, bridging the host's listener to the room. `cargo build -p
  extender-host-macos` green; Windows mirrors it (reviewed-not-compiled here). Build
  the macOS host with `JAVA_HOME` not needed — just `cargo build -p
  extender-host-macos` (uses native-tls via Security.framework).
- **M8e + M8f DESIGN SPECS written** (PR #27): `docs/M8e-webrtc-media.md` (DO =
  signaling only; WebRTC data channel carrying postcard frames first, media track
  later; STUN + Cloudflare-Calls TURN; relay fallback) and `docs/M8f-phone-capture.md`
  (MediaProjection/ReplayKit → same StreamStart/Frame; reuses the M8d viewer; extend
  mobile-ffi with frame encoders). Both phased with a verifiable gate.
- **Next / remaining (hardware-gated, each its own session):**
  - **M8d finish:** decide where the video viewer is served (`apps/web` at `/screens`
    vs bundling the WASM decode into the portal receiver) + an on-hardware
    desktop→browser **video** pass (transport + host-GUI entry are in).
  - **M8e — WebRTC:** M8e-a (`GET /screens/turn` ICE endpoint) + M8e-b
    (`webrtc-spike.html` browser↔browser data channel over the DO) **SHIPPED**
    (opensource-portal PR #10; STUN + serving verified, P2P is browser-verified in
    two tabs). **`webrtc-spike.html` also got a 2-PC pairing UX** (PR #11, deployed
    version 922e7998): a 4-digit code minted on load + a scannable QR (vendored
    generator) encoding the code + the *opposite* role + `auto=1`, so the second PC
    scans/opens the link and auto-connects. (Browser can't read the Wi-Fi SSID, so
    no network details in the QR — WebRTC handles same/cross network via STUN/TURN.)
    Remaining: **M8e-c** (host `webrtc-rs` offerer + data-channel `serve()` →
    desktop→browser video P2P) + M8e-d (RTP media track) — need hardware.
  - **M8f — phone self-capture** (spec ready): start at M8f-a/b (Android
    MediaProjection + mobile-ffi frame encoders); browser viewer is free (M8d reuse).

## Update — 2026-06-28 (Trackpad click-and-drag)

Backlog item *"with the trackpad we need to be able to do a click and drag"*.
Added two complementary ways to drag, with parity across iOS + Android, plus the
host-side fix that makes a held-button drag actually register on macOS.

- **Tap-and-a-half gesture** — a one-finger move that closely follows a tap
  (within 300 ms) presses the left button at the start of the move and releases
  it on lift, so you tap, then tap-hold-drag. A plain quick double-tap still
  double-clicks (the second, stationary tap clicks normally).
- **Drag-lock button** — a new **Drag / Drop** button between Left/Right click
  holds the left button down so any one-finger move drags; tap **Drop** (or the
  centre lock, or leave the screen) to release. The hint text + a `DisposableEffect`
  / `onDisappear` safety release cover the held state.
- **Host fix (macOS):** `crates/host` + `crates/host-macos` now track the held
  left button and post moves as `LeftMouseDragged` (not `MouseMoved`) while it's
  down — Quartz only treats the former as a drag, so without this a held-button
  move wouldn't select text / drag windows. The **Windows host needs no change**
  (`MOUSEEVENTF_MOVE` + a held button drags natively).
- **No protocol change** — uses the existing `Input::MouseButton`/`MouseMoveRelative`,
  so it's backward compatible. For the best macOS drag, release host + app
  together (an old macOS host degrades gracefully — moves just may not drag).
- **Build:** Android `:app:compileDebugKotlin` green. iOS `TrackpadView.swift` and
  the macOS host changes are reviewed-not-compiled on this Windows box (no Xcode /
  no macOS toolchain) — verify the drag on device next macOS+phone session.
- Files: `apps/android/.../MainActivity.kt` (`TrackpadScreen`),
  `apps/ios/ScreenExtender/TrackpadView.swift`, `crates/host/src/main.rs`,
  `crates/host-macos/src/host.rs`.

## Update — 2026-06-28 (Rename saved hosts on every client + capture-teardown fix)

On-device test session (Mac host + iPhone JPM). Follow-ups to the virtual-display
work below.

- **Capture no longer wedges the accept loop.** Removing the streamed display (or
  any SCStream error) killed frame delivery, but `stream_to_client` blocked on
  `rx.recv()` forever, so `serve_video` never returned and the next connect did
  nothing. `serve_video` now attaches an SCStream delegate
  (`new_with_delegate` + `StreamCallbacks`) that flips a `dead` flag on
  error/stop, and `stream_to_client` polls with `recv_timeout` and returns when
  dead/disconnected. **Confirmed on device:** connect → stream → Remove →
  `SCStream stopped` → reconnect creates a fresh display and streams. (`d1ab9dc`)
- **Display rename label = `Friendly (Device)`** e.g. "Screen (iPhone)". The
  virtual-displays panel's per-row **Rename** sets the row's main name (no separate
  "override" line, no Clear button — blank resets). `resolved_name(friendly,
  device)` is the single source of truth; `Display` stores `device_base` so the
  live label updates immediately and re-renaming doesn't nest brackets. (`f8806f2`)
- **Rename saved hosts — shipped on ALL surfaces** (same friendly-name pattern,
  shown as `Custom (host)`):
  - **macOS host** Recent connections list — per-row Rename + inline editor;
    `RecentConn.name` (serde-default), preserved across reconnect. (`0491eee`)
  - **iPhone** Saved Connections — `SavedConnection.customName` +
    `ConnectionStore.setCustomName`; row ⋯ menu → Rename → alert+TextField.
    Built for device + **installed on iPhone JPM** (`xcodebuild` device build,
    `devicectl install`). (`7b1b57b`)
  - **Web** client — `saved.js` `customName`/`setCustomName`; `renderSaved` shows
    a ✎ rename (prompt) + × forget. (`4f23661`)
  - **Android** — `SavedConnection.customName` + `setCustomName` (model was
    already there); added the Rename button + AlertDialog in `SavedConnectionRow`.
    `:app:compileDebugKotlin` clean. (`dcd60e3`)
- **iOS build/install recipe (works):** `xcodegen generate` then
  `xcodebuild -project ScreenExtender.xcodeproj -scheme ScreenExtender -configuration
  Debug -destination 'id=<device-udid>' -allowProvisioningUpdates -derivedDataPath
  build/dd build`, then `xcrun devicectl device install app --device <udid>
  build/dd/Build/Products/Debug-iphoneos/ScreenExtender.app`. Team ZH9C5TS86A,
  automatic signing. The **simulator** build fails to link (xcframework has no
  x86_64 slice — only `ios-arm64` + `ios-arm64-simulator`); device builds are fine.

## Update — 2026-06-27 (macOS host: list / rename / remove virtual displays)

Backlog "rename + delete virtual displays from the PC side" — done for the
**macOS** host (`extender-host-macos`). `cargo build -p extender-host-macos` clean
(one pre-existing `listener_stop` dead-code warning, unrelated). **Needs an
on-device test** (Mac host + iPhone in Second-screen mode) to confirm create →
list → rename → remove behaves.

- **Shim** (`shim/virtual_display.m`): replaced the single `g_display` global with
  an `NSMutableDictionary` keyed by `CGDirectDisplayID` (`@synchronized`-guarded),
  and added `extender_vdisplay_destroy(id)` — removing the dict entry drops the
  last ARC ref so the window server tears the display down.
- **Host** (`host.rs`): new shared `VDisplays` registry (`Arc<Mutex<…>>`):
  `entries: Vec<Display>` (now `Clone`, fields `pub(crate)`) + a `friendly_name`
  override. `ensure_display` rewritten to work against the registry — reconciles
  against `CGDisplay::active_displays()`, reuses a live match (size + resolved
  name), tears down stale/mismatched ones (no leak), and the resolved name is the
  user's `friendly_name` override when set else the connecting device name. New
  `remove_display()` (calls destroy + drops the entry — callable from the GUI
  thread) and `set_friendly_name()`. `serve_session`/`serve_loop`/`run_cli`
  thread the `Arc<Mutex<VDisplays>>` through instead of a server-thread-local
  `Option<Display>`.
- **GUI** (`gui.rs`): a "Virtual displays (n)" collapsing panel — lists each live
  display (name · WxH · id) with a **Remove** button, plus a **Friendly name**
  field (Apply / Clear). The override applies on the next display (re)create
  (a CGVirtualDisplay can't be renamed live), which also stops the label flipping
  per connected device.
- **Single-display reality:** the host still serves one virtual display at a time,
  so the list shows 0–1 entries; it's a `Vec`/registry so the UI + a future
  multi-display host need no reshaping.
- **Windows host:** intentionally NOT changed — it captures a pre-existing
  secondary monitor (whose name belongs to the display driver) rather than
  creating a `CGVirtualDisplay`, so "rename/delete a virtual display we made"
  doesn't map to it. Backlog item is macOS-complete; Windows N/A by design.

## Update — 2026-06-27 (Viewer transparent overlay top bar — web + Android)

Backlog sweep. Web + Android viewers now match the iPhone's transparent overlay;
the input/host-display items still need on-device hardware testing (see below).

- **Android viewer top bar is now a translucent overlay too** (`MainActivity.kt`,
  `AppRoot`). The streaming modes (Mirror / Remote control / Second screen) were a
  `Column { opaque bar; StreamScreen }` — the bar pushed the video down and a tap
  removed it entirely. They're now a `Box { StreamScreen(fillMaxSize); overlay bar
  aligned TopCenter }` with a `Brush.verticalGradient(Black 55% → Transparent)` +
  `statusBarsPadding()`, so the video keeps full height and the bar floats over it
  (tap still toggles `chrome`). The control modes (Clicker / Trackpad) keep the
  normal `Column` flow (their button UIs need the bar above, not overlaid). Added
  imports `Brush`, `statusBarsPadding`. `:app:compileDebugKotlin` BUILD SUCCESSFUL.
- **Web client top bar is now a transparent overlay** (`apps/web/index.html`,
  CSS only). The session-view `.topbar` was a solid `--card` strip above the
  canvas; it's now `position: absolute` over the top of `#stage` with a
  translucent dark gradient (`rgba(0,0,0,.55)→0`) + safe-area top padding, so the
  streaming canvas gets the full height by default — matching the iPhone client.
  `pointer-events: none` on the bar with `pointer-events: auto` on the buttons
  means only the controls capture clicks; the rest of the strip passes through to
  the canvas (important for remote-control mode). Buttons got a translucent
  blurred pill style so they read over bright video. Committed to `main`.

### Screens backlog items still open (need a host + device to verify — NOT done)
- **Trackpad click-and-drag** (input protocol, client+host).
- **Remote control viewer can't click/interact** (input forwarding bug).
- **Host rename/delete of virtual displays** (macOS `CGVirtualDisplay` can't be
  renamed live — needs recreate; + GUI in `host-macos/gui.rs` / Windows host).
- **Android parity + connection-quality audit** vs. the iPhone client.
These touch live input/streaming on a working tool, so they want real hardware in
the loop rather than a blind edit. Branches `feat/ios-device-named-displays`,
`fix/v10-client-recompile`, `build/android-gradlew-exec` remain unmerged.

## Update — 2026-06-27 (v10 client recompile — web, desktop, Android)

Follow-up to the protocol v9→v10 bump below: all clients recompiled against v10.

- **Desktop client** (`extender-client`): rebuilt clean.
- **Web** (`protocol-wasm` → `apps/web/pkg`): rebuilt with `wasm-pack --dev --target
  web`; `node apps/web/verify-wasm.mjs` passes ALL OK at v10. (Stale `encode_hello`
  byte expectation + 3 five-arg `extender_session_connect` test calls fixed — PR #14.)
- **Android**: full toolchain set up on this Mac and the APK built against v10.
  - Installed **NDK r27c** at `~/Library/Android/sdk/android-ndk-r27c` (downloaded
    directly from Google — there was no `sdkmanager`/`cmdline-tools`). Point
    `cargo-ndk` at it with `ANDROID_NDK_HOME=~/Library/Android/sdk/android-ndk-r27c`.
  - Installed Rust targets `aarch64/armv7/x86_64-linux-android` + `cargo-ndk` v4.1.2.
  - Build: `ANDROID_NDK_HOME=… cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o
    apps/android/app/src/main/jniLibs build -p extender-android-jni --release`, then
    `cd apps/android && JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
    ./gradlew assembleDebug`. APK → `apps/android/app/build/outputs/apk/debug/app-debug.apk`.
  - **Fixed:** `apps/android/gradlew` was committed non-executable (100644); restored
    the exec bit so the documented `./gradlew` build works.
  - **Not installed:** no Android device was connected (`adb devices` empty). APK is
    built but needs `adb install -r …` on a device.

All clients are now v10-consistent. The Android Rust targets / `cargo-ndk` / NDK are
one-time installs — future Android builds just need the `cargo ndk` + `./gradlew` steps.

## Update — 2026-06-27 (device-named virtual displays + emoji host icons)

**Shipped this session (iOS + macOS host):**

1. **Saved-host row icons → OS emoji.** `ConnectionStore.deviceEmoji(_:)` replaces
   the old SF-Symbol `deviceSymbol`: macOS → 🍎, Windows → 🪟, Linux → 🐧, unknown
   → 🖥️. Rendered in `ConnectView.savedRow` (kept the orange-tinted tile). The row
   title is the host's `hostname` (PC name) with `ip:port` underneath — unchanged.

2. **Virtual displays named after the connecting device.** Protocol bumped
   **v9 → v10**: added `device_name: String` to `ClientHello` (so it is no longer
   `Copy`) and `ClientPlatform::device_label()`. The macOS host threads the name
   `read_hello → serve_session → ensure_display → extender_vdisplay_create`, and the
   ObjC shim (`virtual_display.m`) sets `descriptor.name` from it. The display is
   **recreated when the name changes** (a `CGVirtualDisplay` can't be renamed live),
   so swapping between two same-model devices relabels the macOS display.
   - **Tier A** (no name sent) → generic label (`iOS device`, `Windows PC`, …).
   - **Tier B** → iOS app has a **"This device's name"** field in the connect
     screen's *Advanced* section (`ConnectionStore` `deviceDisplayName` in
     UserDefaults; defaults to `UIDevice.current.name`, i.e. "iPhone" on iOS 16+).
     Sent via the FFI: `extender_session_connect(..., device_name)`.
   - **Windows host:** intentionally ignores the name — it captures a pre-existing
     secondary monitor whose name belongs to the display driver, not our code.

**Deploy state:**
- Branch `feat/ios-device-named-displays` (NOT yet merged to `main`, NOT pushed as
  of writing — confirm before relying on this).
- iOS app **built (Release) and installed on "iPhone JPM" (iPhone 15 Pro)** via
  `devicectl` over the network tunnel. xcframework rebuilt (FFI signature changed):
  `libextender_mobile_ffi.a`, slices `ios-arm64` + `ios-arm64-simulator`.
- macOS host rebuilt (`cargo build -p extender-host-macos --release`); whole
  workspace `cargo check --all-targets` is green.

**⚠️ Breaking protocol change (v9 → v10).** iOS + macOS host are rebuilt and
consistent. **Android app, web client, and desktop client have stale binaries** —
their source is updated (they send an empty `device_name`) but they must be
**recompiled** to interoperate with a v10 host. Old builds will fail the handshake.

**Left / next:**
- Rebuild + redeploy Android / web / desktop client against protocol v10.
- Optional: have Android send `Build.MODEL` and the web client send a name (both
  currently send `""`); would need their respective FFI/JS call sites extended.
- The iOS "device name" field lives under *Advanced* — consider surfacing it more
  prominently if users don't find it.

## 1. Project baseline

Universal Screens: a Rust core (`crates/`) driving native clients (iOS, Android,
web, desktop) that connect to a host (`extender-host-macos`, `extender-host-windows`)
to act as a second screen / remote control / presentation clicker. The iOS app
(`apps/ios`) is assembled with `xcodegen` from `project.yml` and links the Rust core
through the C ABI in `crates/mobile-ffi` (`extender_ffi.h`) via
`ExtenderMobile.xcframework`. Build/run notes live in `apps/ios/README.md`.
