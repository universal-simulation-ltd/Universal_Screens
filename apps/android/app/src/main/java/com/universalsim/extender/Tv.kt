package com.universalsim.extender

import android.content.Context
import android.content.pm.PackageManager
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

fun isTv(context: Context): Boolean {
    val pm = context.packageManager
    // older Fire TVs only report the amazon one
    return pm.hasSystemFeature(PackageManager.FEATURE_LEANBACK) ||
        pm.hasSystemFeature("amazon.hardware.fire_tv")
}

fun hasCamera(context: Context): Boolean =
    context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)

// the default focus tint is basically invisible from the couch
fun Modifier.focusRing(radius: Dp = 16.dp): Modifier = composed {
    var focused by remember { mutableStateOf(false) }
    onFocusChanged { focused = it.hasFocus }
        .border(3.dp, if (focused) BrandOrange else Color.Transparent, RoundedCornerShape(radius))
}

// otherwise nothing is selected until the first press, which lands on the top bar
@Composable
fun rememberTvFocus(): FocusRequester {
    val context = LocalContext.current
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) {
        if (isTv(context)) runCatching { focus.requestFocus() }
    }
    return focus
}

// the on-screen keyboard covers everything, so only open it on OK
fun Modifier.okToType(editing: Boolean, onEditing: (Boolean) -> Unit): Modifier =
    onFocusChanged { if (!it.hasFocus) onEditing(false) }
        .onPreviewKeyEvent {
            val ok = it.key == Key.DirectionCenter || it.key == Key.Enter
            if (editing || !ok) return@onPreviewKeyEvent false
            if (it.type == KeyEventType.KeyUp) onEditing(true)
            true
        }

// text fields eat up/down, so a remote gets stuck in them
fun Modifier.dpadCanLeave(): Modifier = composed {
    val focus = LocalFocusManager.current
    onPreviewKeyEvent {
        if (it.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        when (it.key) {
            Key.DirectionUp -> focus.moveFocus(FocusDirection.Up)
            Key.DirectionDown -> focus.moveFocus(FocusDirection.Down)
            else -> false
        }
    }
}
