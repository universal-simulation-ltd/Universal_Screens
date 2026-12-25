import SwiftUI
import UIKit

/// The phone's own keyboard for Remote control (James, 2026-12-19: "can we use
/// the phone's OSK to write in input fields"). A hidden view that takes the
/// keyboard's input and sends it to the computer: letters, emoji and other
/// languages as typed text (`Input::Text`, which every host types), Delete as
/// Backspace and Return as Enter, so it lands in whatever field has focus there.
///
/// Autocorrect, predictions and smart punctuation are off: the computer gets
/// each key as it's pressed, and a correction arriving afterwards would be
/// typed on top of what was already sent.
struct RemoteKeyboard: UIViewRepresentable {
    let session: ExtenderSession
    let modifiers: RemoteModifiers
    @Binding var active: Bool

    func makeUIView(context: Context) -> KeyCatcherView {
        let v = KeyCatcherView()
        v.session = session
        v.modifiers = modifiers
        v.onResign = { DispatchQueue.main.async { active = false } }
        return v
    }

    func updateUIView(_ v: KeyCatcherView, context: Context) {
        v.session = session
        if active, !v.isFirstResponder {
            DispatchQueue.main.async { _ = v.becomeFirstResponder() }
        } else if !active, v.isFirstResponder {
            DispatchQueue.main.async { _ = v.resignFirstResponder() }
        }
    }
}

final class KeyCatcherView: UIView, UIKeyInput {
    weak var session: ExtenderSession?
    var modifiers = RemoteModifiers()
    var onResign: (() -> Void)?

    override var canBecomeFirstResponder: Bool { true }
    override func resignFirstResponder() -> Bool {
        let r = super.resignFirstResponder()
        onResign?()
        return r
    }

    // Always "has text", so Delete is never greyed out: the field is on the computer.
    var hasText: Bool { true }

    func insertText(_ text: String) {
        if text == "\n" {
            modifiers.tap(HidKeys.enter, on: session)
        } else if text == "\t" {
            modifiers.tap(HidKeys.tab, on: session)
        } else {
            modifiers.type(text, on: session)
        }
    }

    func deleteBackward() { modifiers.tap(HidKeys.backspace, on: session) }

    // UITextInputTraits: every key reaches the computer as typed.
    var autocorrectionType: UITextAutocorrectionType = .no
    var autocapitalizationType: UITextAutocapitalizationType = .none
    var spellCheckingType: UITextSpellCheckingType = .no
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no
    var smartInsertDeleteType: UITextSmartInsertDeleteType = .no
    var inlinePredictionType: UITextInlinePredictionType = .no
    var keyboardType: UIKeyboardType = .default
    var returnKeyType: UIReturnKeyType = .default
}

/// The modifiers tapped in the key row, waiting for the key they go with: tap
/// Cmd, then C. They are sent only around that key, then let go (James,
/// 2026-12-22), so nothing can be left held down on the computer.
@Observable final class RemoteModifiers {
    private(set) var armed: [UInt32] = []

    func toggle(_ hid: UInt32) {
        if armed.contains(hid) { armed.removeAll { $0 == hid } } else { armed.append(hid) }
    }

    func clear() { if !armed.isEmpty { armed = [] } }

    /// Taps `hid` with what is armed. `keep` while a held key repeats, so
    /// Shift and a held arrow goes on selecting.
    func tap(_ hid: UInt32, on session: ExtenderSession?, keep: Bool = false) {
        session?.tapKey(hid, with: armed)
        if !keep { clear() }
    }

    /// Typed text: a shortcut if something is armed and the character has a key,
    /// otherwise text as usual.
    func type(_ text: String, on session: ExtenderSession?) {
        if !armed.isEmpty, let key = HidKeys.key(for: text) {
            let shift = key.shift && !armed.contains(HidKeys.shift)
            session?.tapKey(key.hid, with: shift ? armed + [HidKeys.shift] : armed)
        } else {
            session?.sendText(text)
        }
        clear()
    }
}

/// The keys a phone keyboard doesn't have, in a row above Left / Right while
/// typing in Remote control (James, 2026-12-22: "access to keyboard functions
/// to do common things like tab, arrow directions"). The first ones fit across
/// the phone; the rest scroll in, with the last one cut off and faded to show
/// it. Holding an arrow or Delete repeats it, as on a real keyboard. A modifier
/// lights up and waits for the next key; tapping it again lets it go.
struct RemoteKeyRow: View {
    let session: ExtenderSession
    let modifiers: RemoteModifiers
    /// The computer's system ("macos", "windows", "linux"), which names the
    /// modifiers and orders them by use.
    let os: String
    /// Text copied on this phone, to type on the computer.
    let onPaste: (String) -> Void

    fileprivate struct Key: Identifiable {
        let id: UInt32
        var label: String?
        var symbol: String?
        let name: String
        var repeats = false
        var modifier = false
    }

    private var firstKeys: [Key] {
        let shift = Key(id: HidKeys.shift, label: "Shift", name: "Shift", modifier: true)
        let control = Key(id: HidKeys.control, label: "Ctrl", name: "Control", modifier: true)
        let mods = os == "macos"
            ? [Key(id: HidKeys.command, label: "Cmd", name: "Command", modifier: true), shift,
               Key(id: HidKeys.alt, label: "Option", name: "Option", modifier: true), control]
            : [control, shift, Key(id: HidKeys.alt, label: "Alt", name: "Alt", modifier: true),
               Key(id: HidKeys.command, label: os == "linux" ? "Super" : "Win",
                   name: os == "linux" ? "Super" : "Windows key", modifier: true)]
        return [
            Key(id: HidKeys.escape, label: "Esc", name: "Escape"),
            Key(id: HidKeys.tab, label: "Tab", name: "Tab"),
            Key(id: HidKeys.arrowLeft, symbol: "arrow.left", name: "Left arrow", repeats: true),
            Key(id: HidKeys.arrowDown, symbol: "arrow.down", name: "Down arrow", repeats: true),
            Key(id: HidKeys.arrowUp, symbol: "arrow.up", name: "Up arrow", repeats: true),
            Key(id: HidKeys.arrowRight, symbol: "arrow.right", name: "Right arrow", repeats: true),
        ] + mods
    }

    private var lastKeys: [Key] {
        [
            Key(id: HidKeys.forwardDelete, label: "Del", name: "Forward delete", repeats: true),
            Key(id: HidKeys.home, label: "Home", name: "Home"),
            Key(id: HidKeys.end, label: "End", name: "End"),
            Key(id: HidKeys.pageUp, label: "Pg Up", name: "Page up", repeats: true),
            Key(id: HidKeys.pageDown, label: "Pg Dn", name: "Page down", repeats: true),
        ]
    }

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(firstKeys) { RemoteKeyButton(key: $0, session: session, modifiers: modifiers) }
                // The system's own button: it hands over the text without the
                // "Allow Paste?" question a plain read of the clipboard brings.
                PasteButton(payloadType: String.self) { copied in
                    if let text = copied.first { onPaste(text) }
                }
                .labelStyle(.titleOnly)
                .buttonBorderShape(.roundedRectangle(radius: 10))
                .tint(.black)
                .frame(minHeight: 44)
                ForEach(lastKeys) { RemoteKeyButton(key: $0, session: session, modifiers: modifiers) }
            }
            .padding(.trailing, 28) // the last key scrolls clear of the fade
        }
        .frame(height: 44)
        .mask {
            HStack(spacing: 0) {
                Color.black
                LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing)
                    .frame(width: 28)
            }
        }
    }
}

private struct RemoteKeyButton: View {
    let key: RemoteKeyRow.Key
    let session: ExtenderSession
    let modifiers: RemoteModifiers
    @State private var repeating: Task<Void, Never>?
    @State private var repeated = false

    var body: some View {
        let on = key.modifier && modifiers.armed.contains(key.id)
        Button {
            if repeated { return } // the hold already pressed it
            haptic()
            if key.modifier { modifiers.toggle(key.id) } else { modifiers.tap(key.id, on: session) }
        } label: {
            Group {
                if let symbol = key.symbol { Image(systemName: symbol) } else { Text(key.label ?? "") }
            }
            .font(.callout.weight(.semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, 10)
            .frame(minWidth: 50, minHeight: 44)
            .background(on ? Color.brandFill : Color.black.opacity(0.6),
                        in: RoundedRectangle(cornerRadius: 10))
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(PressReporting(changed: pressChanged))
        .onDisappear { repeating?.cancel() }
        .accessibilityLabel(key.name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func haptic() { UIImpactFeedbackGenerator(style: .light).impactOccurred() }

    /// The finger went down, or came up or moved on to scroll the row. Repeats
    /// here rather than with `buttonRepeatBehavior`, which doesn't say when the
    /// hold ends, and that is when an armed modifier is let go.
    private func pressChanged(_ down: Bool) {
        repeating?.cancel()
        repeating = nil
        if down {
            repeated = false
            guard key.repeats else { return }
            repeating = Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(400))
                while !Task.isCancelled {
                    repeated = true
                    haptic()
                    modifiers.tap(key.id, on: session, keep: true)
                    try? await Task.sleep(for: .milliseconds(80))
                }
            }
        } else if repeated {
            modifiers.clear()
            // Once this release's own tap has been and gone. Not left to the next
            // press: a quick tap can come and go without being reported here.
            DispatchQueue.main.async { repeated = false }
        }
    }
}

private struct PressReporting: ButtonStyle {
    let changed: (Bool) -> Void
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.6 : 1)
            .onChange(of: configuration.isPressed) { _, down in changed(down) }
    }
}
