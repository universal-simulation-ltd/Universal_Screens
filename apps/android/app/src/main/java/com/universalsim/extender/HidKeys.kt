package com.universalsim.extender

/** USB-HID keyboard usage ids, matching the host's `hid_to_macos` map. */
object HidKeys {
    const val ARROW_RIGHT = 0x4F // next slide
    const val ARROW_LEFT = 0x50  // previous slide
    const val PAGE_DOWN = 0x4E   // next slide (what physical clickers send)
    const val PAGE_UP = 0x4B     // previous slide
    const val HOME = 0x4A        // first slide
    const val END = 0x4D         // last slide
    const val ESCAPE = 0x29      // end slideshow
    const val F5 = 0x3E          // start slideshow (PowerPoint)
    const val PERIOD = 0x37      // blank (Keynote / Google Slides)
    const val B = 0x05           // blank (PowerPoint)
    const val TAB = 0x2B
    const val FORWARD_DELETE = 0x4C
    const val ARROW_DOWN = 0x51
    const val ARROW_UP = 0x52
    const val CONTROL = 0xE0
    const val SHIFT = 0xE1
    const val ALT = 0xE2         // Option on a Mac
    const val COMMAND = 0xE3     // the Windows key on a PC

    /**
     * The key that types [c] on its own, for a shortcut (Cmd then C), and whether
     * it needs Shift. Null for anything without one. Matches the iPhone's.
     */
    fun keyFor(c: Char): Pair<Int, Boolean>? = when (c) {
        in 'a'..'z' -> 0x04 + (c - 'a') to false
        in 'A'..'Z' -> 0x04 + (c - 'A') to true
        in '1'..'9' -> 0x1E + (c - '1') to false
        '0' -> 0x27 to false
        ' ' -> 0x2C to false
        '-' -> 0x2D to false
        '=' -> 0x2E to false
        '+' -> 0x2E to true
        '[' -> 0x2F to false
        ']' -> 0x30 to false
        ';' -> 0x33 to false
        '\'' -> 0x34 to false
        ',' -> 0x36 to false
        '.' -> 0x37 to false
        '/' -> 0x38 to false
        '?' -> 0x38 to true
        else -> null
    }
}

/** Touch phases, matching the protocol's `TouchPhase`. */
object TouchPhase {
    const val BEGAN = 0
    const val MOVED = 1
    const val ENDED = 2
    const val CANCELLED = 3
}
