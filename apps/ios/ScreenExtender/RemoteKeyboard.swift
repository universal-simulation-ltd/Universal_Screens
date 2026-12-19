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
