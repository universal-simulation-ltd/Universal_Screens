package com.universalsim.extender

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * The modifiers tapped in the key row, waiting for the key they go with: tap
 * Cmd, then C. They are sent only around that key, then let go, so nothing can
 * be left held down on the computer. Matches the iPhone's `RemoteModifiers`.
 */
class RemoteModifiers {
    var armed by mutableStateOf(emptyList<Int>())
        private set

    fun toggle(hid: Int) {
        armed = if (hid in armed) armed - hid else armed + hid
    }

    fun clear() {
        if (armed.isNotEmpty()) armed = emptyList()
    }

    /** Taps [hid] with what is armed; [keep] while a held key repeats. */
    fun tap(session: ExtenderSession?, hid: Int, keep: Boolean = false) {
        session?.tapKey(hid, armed)
        if (!keep) clear()
    }

    /** Sends [c] as a shortcut if something is armed and it has a key; false to type it. */
    fun shortcut(session: ExtenderSession?, c: Char): Boolean {
        if (armed.isEmpty()) return false
        val (hid, shift) = HidKeys.keyFor(c) ?: return false
        session?.tapKey(hid, if (shift && HidKeys.SHIFT !in armed) armed + HidKeys.SHIFT else armed)
        clear()
        return true
    }
}

private class RemoteKey(
    val hid: Int,
    val label: String,
    val name: String,
    val repeats: Boolean = false,
    val modifier: Boolean = false,
)

/** The modifiers as the computer's own keyboard names them, the most used first. */
private fun modifierKeys(os: String): List<RemoteKey> {
    val shift = RemoteKey(HidKeys.SHIFT, "Shift", "Shift", modifier = true)
    val control = RemoteKey(HidKeys.CONTROL, "Ctrl", "Control", modifier = true)
    return if (os == "macos") listOf(
        RemoteKey(HidKeys.COMMAND, "Cmd", "Command", modifier = true), shift,
        RemoteKey(HidKeys.ALT, "Option", "Option", modifier = true), control,
    ) else listOf(
        control, shift, RemoteKey(HidKeys.ALT, "Alt", "Alt", modifier = true),
        if (os == "linux") RemoteKey(HidKeys.COMMAND, "Super", "Super", modifier = true)
        else RemoteKey(HidKeys.COMMAND, "Win", "Windows key", modifier = true),
    )
}

private val FIRST_KEYS = listOf(
    RemoteKey(HidKeys.ESCAPE, "Esc", "Escape"),
    RemoteKey(HidKeys.TAB, "Tab", "Tab"),
    RemoteKey(HidKeys.ARROW_LEFT, "←", "Left arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_DOWN, "↓", "Down arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_UP, "↑", "Up arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_RIGHT, "→", "Right arrow", repeats = true),
)

private val LAST_KEYS = listOf(
    RemoteKey(HidKeys.FORWARD_DELETE, "Del", "Forward delete", repeats = true),
    RemoteKey(HidKeys.HOME, "Home", "Home"),
    RemoteKey(HidKeys.END, "End", "End"),
    RemoteKey(HidKeys.PAGE_UP, "Pg Up", "Page up", repeats = true),
    RemoteKey(HidKeys.PAGE_DOWN, "Pg Dn", "Page down", repeats = true),
)

/**
 * The keys a phone keyboard doesn't have, in a row above Left / Right while
 * typing in Remote control (James, 2026-12-22: "access to keyboard functions to
 * do common things like tab, arrow directions"). The first ones fit across the
 * phone; the rest scroll in, faded at the edge to show it. Holding an arrow or
 * Delete repeats it. A modifier lights up and waits for the next key; tapping it
 * again lets it go. [os] names the modifiers. Paste types what was copied on this
 * phone. Matches the iPhone's `RemoteKeyRow`.
 */
@Composable
fun RemoteKeyRow(session: ExtenderSession, modifiers: RemoteModifiers, os: String, onPaste: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
            .drawWithContent {
                drawContent()
                val fade = 28.dp.toPx()
                drawRect(
                    Brush.horizontalGradient(
                        listOf(Color.Black, Color.Transparent), startX = size.width - fade, endX = size.width,
                    ),
                    topLeft = Offset(size.width - fade, 0f),
                    blendMode = BlendMode.DstIn,
                )
            }
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        (FIRST_KEYS + modifierKeys(os)).forEach { key(it.hid) { KeyButton(it, session, modifiers) } }
        PasteButton(onPaste)
        LAST_KEYS.forEach { key(it.hid) { KeyButton(it, session, modifiers) } }
        Spacer(Modifier.width(22.dp)) // the last key scrolls clear of the fade
    }
}

@Composable
private fun PasteButton(onPaste: () -> Unit) {
    val view = LocalView.current
    Box(
        modifier = Modifier
            .height(44.dp)
            .defaultMinSize(minWidth = 50.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(onClickLabel = "Type what you copied on this phone", role = Role.Button) {
                view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                onPaste()
            }
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text("Paste", color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun KeyButton(key: RemoteKey, session: ExtenderSession, modifiers: RemoteModifiers) {
    val on = key.modifier && key.hid in modifiers.armed
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    fun press(keep: Boolean = false) {
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        if (key.modifier) modifiers.toggle(key.hid) else modifiers.tap(session, key.hid, keep)
    }
    Box(
        modifier = Modifier
            .height(44.dp)
            .defaultMinSize(minWidth = 50.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (on) Color(0xFFE05504) else Color.Black.copy(alpha = 0.6f))
            .pointerInput(key.hid, session, modifiers) {
                detectTapGestures(onPress = {
                    var repeated = false
                    val repeating = if (key.repeats) {
                        scope.launch {
                            delay(400)
                            while (true) {
                                repeated = true
                                press(keep = true)
                                delay(80)
                            }
                        }
                    } else null
                    // False when the finger went on to scroll the row instead.
                    val released = tryAwaitRelease()
                    repeating?.cancel()
                    if (repeated) modifiers.clear() else if (released) press()
                })
            }
            .clearAndSetSemantics {
                contentDescription = key.name
                role = Role.Button
                if (key.modifier) selected = on
                onClick { press(); true }
            }
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(key.label, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
    }
}
