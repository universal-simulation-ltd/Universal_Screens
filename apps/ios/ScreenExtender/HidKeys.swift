import Foundation

/// USB-HID keyboard usage ids for the clicker, mirroring the `EXTENDER_KEY_*`
/// defines in `extender_ffi.h` and the host's keymap.
enum HidKeys {
    static let pageUp: UInt32 = 0x4B // previous slide
    static let pageDown: UInt32 = 0x4E // next slide
    static let home: UInt32 = 0x4A // first slide
    static let end: UInt32 = 0x4D // last slide
    static let escape: UInt32 = 0x29 // end slideshow
    static let f5: UInt32 = 0x3E // start slideshow (PowerPoint)
    static let b: UInt32 = 0x05 // blank (PowerPoint)
    static let period: UInt32 = 0x37 // blank (Keynote / Google Slides)
    static let enter: UInt32 = 0x28 // Return, from the phone's keyboard
    static let backspace: UInt32 = 0x2A // Delete, from the phone's keyboard
    static let tab: UInt32 = 0x2B
    static let forwardDelete: UInt32 = 0x4C
    static let arrowRight: UInt32 = 0x4F
    static let arrowLeft: UInt32 = 0x50
    static let arrowDown: UInt32 = 0x51
    static let arrowUp: UInt32 = 0x52
    static let control: UInt32 = 0xE0
    static let shift: UInt32 = 0xE1
    static let alt: UInt32 = 0xE2 // Option on a Mac
    static let command: UInt32 = 0xE3 // the Windows key on a PC

    /// The key that types `text` on its own, for a shortcut (Cmd then C), and
    /// whether it needs Shift. Nil for anything without one, such as an emoji.
    static func key(for text: String) -> (hid: UInt32, shift: Bool)? {
        guard text.unicodeScalars.count == 1, let c = text.unicodeScalars.first else { return nil }
        switch c {
        case "a"..."z": return (0x04 + c.value - 97, false)
        case "A"..."Z": return (0x04 + c.value - 65, true)
        case "1"..."9": return (0x1E + c.value - 49, false)
        case "0": return (0x27, false)
        case " ": return (0x2C, false)
        case "-": return (0x2D, false)
        case "=": return (0x2E, false)
        case "+": return (0x2E, true)
        case "[": return (0x2F, false)
        case "]": return (0x30, false)
        case ";": return (0x33, false)
        case "'": return (0x34, false)
        case ",": return (0x36, false)
        case ".": return (0x37, false)
        case "/": return (0x38, false)
        case "?": return (0x38, true)
        default: return nil
        }
    }
}
