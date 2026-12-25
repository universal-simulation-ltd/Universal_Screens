package com.universalsim.extender

import android.content.ClipboardManager
import android.content.Context
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable

/**
 * Text copied on this phone, typed on the computer by Paste in Remote control's
 * key row. It goes as ordinary typing, so any computer takes it, into whatever
 * has the cursor there. Matches the iPhone's `PastedText`.
 */
class PastedText(raw: String) {
    val lines: List<String> = raw.replace("\r\n", "\n").replace('\r', '\n').trimEnd('\n').split('\n')
    val isEmpty = lines.all { it.isEmpty() }
    /** Typing is slow going for a whole document, and there is no stopping it. */
    val tooLong = raw.length > MAX_LENGTH

    /**
     * What to send, in order: text in short pieces, and `null` for an Enter.
     * A Mac takes 20 UTF-16 units at a time and drops the rest.
     */
    fun pieces(enter: Boolean): List<String?> {
        val text = if (enter) lines else listOf(lines.joinToString(" "))
        return text.flatMapIndexed { i, line -> (if (i > 0) listOf(null) else emptyList()) + chunks(line) }
    }

    fun typeOn(session: ExtenderSession, enter: Boolean) = pieces(enter).forEach {
        if (it == null) session.tapKey(HID_ENTER) else session.sendText(it)
    }

    companion object {
        const val MAX_LENGTH = 10_000
        private const val PIECE = 16
        private const val HID_ENTER = 0x28
        private const val JOINER = 0x200D

        /** Pieces of at most [PIECE] units that never split an emoji or an accent. */
        private fun chunks(line: String): List<String> {
            val out = mutableListOf<String>()
            var start = 0
            var safe = 0 // the last place it may be cut
            var i = 0
            var joined = false
            while (i < line.length) {
                val c = line.codePointAt(i)
                val extends = joined || c == JOINER || Character.getType(c).let {
                    it == Character.NON_SPACING_MARK.toInt() || it == Character.ENCLOSING_MARK.toInt() ||
                        it == Character.COMBINING_SPACING_MARK.toInt()
                } || c in 0x1F3FB..0x1F3FF
                if (!extends) safe = i
                joined = c == JOINER
                i += Character.charCount(c)
                if (i - start > PIECE && safe > start) {
                    out += line.substring(start, safe)
                    start = safe
                }
            }
            if (start < line.length) out += line.substring(start)
            return out
        }

        /** What is on this phone's clipboard, or null when it holds no text. */
        fun fromClipboard(context: Context): PastedText? {
            val clip = (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).primaryClip
            val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text ?: return null
            return PastedText(text.toString()).takeUnless { it.isEmpty }
        }
    }
}

/**
 * Asked before typing several lines, because Enter sends a message in a chat
 * and runs a command in a terminal; and said when the text is too long.
 */
@Composable
fun PasteQuestion(text: PastedText, onType: (enter: Boolean) -> Unit, onDismiss: () -> Unit) {
    if (text.tooLong) {
        AlertDialog(
            onDismissRequest = onDismiss,
            title = { Text("Too long to paste") },
            text = { Text("Up to 10,000 characters can be typed on the computer at a time.") },
            confirmButton = { TextButton(onClick = onDismiss) { Text("OK") } },
        )
    } else {
        AlertDialog(
            onDismissRequest = onDismiss,
            title = { Text("Paste ${text.lines.size} lines") },
            text = { Text("Press Enter on the computer after each line? In a chat that sends each one.") },
            confirmButton = { TextButton(onClick = { onType(true) }) { Text("Press Enter") } },
            dismissButton = { TextButton(onClick = { onType(false) }) { Text("All on one line") } },
        )
    }
}
