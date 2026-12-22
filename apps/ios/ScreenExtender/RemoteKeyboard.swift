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
    @Binding var active: Bool

    func makeUIView(context: Context) -> KeyCatcherView {
        let v = KeyCatcherView()
        v.session = session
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
            session?.tapKey(HidKeys.enter)
        } else if text == "\t" {
            session?.tapKey(HidKeys.tab)
        } else {
            session?.sendText(text)
        }
    }

    func deleteBackward() { session?.tapKey(HidKeys.backspace) }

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

/// The keys a phone keyboard doesn't have, in a row above Left / Right while
/// typing in Remote control (James, 2026-12-22: "access to keyboard functions
/// to do common things like tab, arrow directions"). The first ones fit across
/// the phone; the rest scroll in, with the last one cut off and faded to show
/// it. Holding an arrow or Delete repeats it, as on a real keyboard.
struct RemoteKeyRow: View {
    let session: ExtenderSession

    private struct Key: Identifiable {
        let id: UInt32
        var label: String?
        var symbol: String?
        let name: String
        var repeats = false
    }

    private let keys: [Key] = [
        Key(id: HidKeys.escape, label: "Esc", name: "Escape"),
        Key(id: HidKeys.tab, label: "Tab", name: "Tab"),
        Key(id: HidKeys.arrowLeft, symbol: "arrow.left", name: "Left arrow", repeats: true),
        Key(id: HidKeys.arrowDown, symbol: "arrow.down", name: "Down arrow", repeats: true),
        Key(id: HidKeys.arrowUp, symbol: "arrow.up", name: "Up arrow", repeats: true),
        Key(id: HidKeys.arrowRight, symbol: "arrow.right", name: "Right arrow", repeats: true),
        Key(id: HidKeys.forwardDelete, label: "Del", name: "Forward delete", repeats: true),
        Key(id: HidKeys.home, label: "Home", name: "Home"),
        Key(id: HidKeys.end, label: "End", name: "End"),
        Key(id: HidKeys.pageUp, label: "Pg Up", name: "Page up", repeats: true),
        Key(id: HidKeys.pageDown, label: "Pg Dn", name: "Page down", repeats: true),
    ]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(keys) { key in button(key) }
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

    private func button(_ key: Key) -> some View {
        Button {
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            session.tapKey(key.id)
        } label: {
            Group {
                if let symbol = key.symbol { Image(systemName: symbol) } else { Text(key.label ?? "") }
            }
            .font(.callout.weight(.semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, 10)
            .frame(minWidth: 50, minHeight: 44)
            .background(Color.black.opacity(0.6), in: RoundedRectangle(cornerRadius: 10))
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
        .buttonRepeatBehavior(key.repeats ? .enabled : .disabled)
        .accessibilityLabel(key.name)
    }
}
