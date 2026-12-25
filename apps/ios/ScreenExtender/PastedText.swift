import Foundation

/// Text copied on this phone, typed on the computer by Paste in Remote
/// control's key row. It goes as ordinary typing, so any computer takes it,
/// into whatever has the cursor there. Matches Android's `PastedText`.
struct PastedText {
    let lines: [String]
    /// Typing is slow going for a whole document, and there is no stopping it.
    let tooLong: Bool

    static let maxLength = 10_000
    /// A Mac takes 20 UTF-16 units at a time and drops the rest.
    private static let piece = 16

    /// Nil when there is nothing to type.
    init?(_ raw: String) {
        var text = raw.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
        while text.hasSuffix("\n") { text.removeLast() }
        guard !text.isEmpty else { return nil }
        lines = text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        tooLong = raw.utf16.count > Self.maxLength
    }

    /// What to send, in order: text in short pieces, and nil for an Enter.
    func pieces(enter: Bool) -> [String?] {
        guard enter else { return Self.chunks(lines.joined(separator: " ")) }
        return lines.enumerated().flatMap { i, line in (i > 0 ? [nil] : []) + Self.chunks(line) }
    }

    /// Whole characters, so an emoji or an accent is never cut in two.
    private static func chunks(_ line: String) -> [String?] {
        var out: [String?] = []
        var now = ""
        for c in line {
            if !now.isEmpty, now.utf16.count + c.utf16.count > piece {
                out.append(now)
                now = ""
            }
            now.append(c)
        }
        if !now.isEmpty { out.append(now) }
        return out
    }
}
