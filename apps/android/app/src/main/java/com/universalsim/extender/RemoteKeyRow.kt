package com.universalsim.extender

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.background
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
import androidx.compose.runtime.rememberCoroutineScope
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private class RemoteKey(val hid: Int, val label: String, val name: String, val repeats: Boolean = false)

private val REMOTE_KEYS = listOf(
    RemoteKey(HidKeys.ESCAPE, "Esc", "Escape"),
    RemoteKey(HidKeys.TAB, "Tab", "Tab"),
    RemoteKey(HidKeys.ARROW_LEFT, "←", "Left arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_DOWN, "↓", "Down arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_UP, "↑", "Up arrow", repeats = true),
    RemoteKey(HidKeys.ARROW_RIGHT, "→", "Right arrow", repeats = true),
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
 * Delete repeats it. Matches the iPhone's `RemoteKeyRow`.
 */
@Composable
fun RemoteKeyRow(session: ExtenderSession) {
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
        REMOTE_KEYS.forEach { KeyButton(it, session) }
        Spacer(Modifier.width(22.dp)) // the last key scrolls clear of the fade
    }
}

@Composable
private fun KeyButton(key: RemoteKey, session: ExtenderSession) {
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    fun press() {
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        session.tapKey(key.hid)
    }
    Box(
        modifier = Modifier
            .height(44.dp)
            .defaultMinSize(minWidth = 50.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(Color.Black.copy(alpha = 0.6f))
            .pointerInput(key, session) {
                detectTapGestures(onPress = {
                    var repeated = false
                    val repeating = if (key.repeats) {
                        scope.launch {
                            delay(400)
                            while (true) {
                                repeated = true
                                press()
                                delay(80)
                            }
                        }
                    } else null
                    // False when the finger went on to scroll the row instead.
                    val released = tryAwaitRelease()
                    repeating?.cancel()
                    if (released && !repeated) press()
                })
            }
            .clearAndSetSemantics {
                contentDescription = key.name
                role = Role.Button
                onClick { press(); true }
            }
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(key.label, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
    }
}
