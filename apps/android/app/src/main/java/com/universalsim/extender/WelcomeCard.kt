package com.universalsim.extender

import android.content.Context
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * The suite's welcome card (SDK `<WelcomeCard>`, 2026-12-18), drawn natively:
 * a centred card over a dimmed screen, the app's icon, "Welcome to Universal
 * Screens" and one paragraph on what it does. Shown ONCE TO EVERYONE, people
 * who had the app before included (James: "show it to people even if they
 * already have the app"). A tap anywhere, the ✕ or Back closes it for good;
 * Tune ▸ Reset to defaults brings it back. Port of iOS's `WelcomeCard`
 * (ScreenExtenderApp.swift).
 *
 * ⓘ No language line: the app's own screens are English-only, and Tune's
 * Language switches only the knowledge base.
 */
object Welcome {
    private fun prefs(context: Context) = context.getSharedPreferences("welcome", Context.MODE_PRIVATE)
    fun seen(context: Context): Boolean = prefs(context).getBoolean("seen", false)
    fun markSeen(context: Context) { prefs(context).edit().putBoolean("seen", true).apply() }
    fun reset(context: Context) { prefs(context).edit().remove("seen").apply() }
}

@Composable
fun WelcomeCard(onClose: () -> Unit) {
    androidx.activity.compose.BackHandler(onBack = onClose)
    val noRipple = remember { MutableInteractionSource() }
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.55f))
            .clickable(interactionSource = noRipple, indication = null, onClick = onClose),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .padding(24.dp)
                .widthIn(max = 360.dp)
                .shadow(24.dp, RoundedCornerShape(24.dp))
                .background(
                    Brush.linearGradient(listOf(Color(0xFF7C2D12), Color(0xFFC2410C))),
                    RoundedCornerShape(24.dp),
                ),
        ) {
            Column(
                Modifier.padding(start = 24.dp, end = 24.dp, top = 32.dp, bottom = 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Image(
                    painterResource(R.drawable.app_icon),
                    contentDescription = null,
                    modifier = Modifier.size(72.dp).clip(RoundedCornerShape(16.dp)),
                )
                Text(
                    "Welcome to Universal Screens",
                    color = Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.semantics { heading() },
                )
                Text(
                    "Use your phone as a clicker, trackpad, remote control, mirror or second screen for your computer. Put Universal Screens on the computer too, then connect over the same Wi-Fi.",
                    color = Color.White,
                    fontSize = 16.sp,
                    lineHeight = 22.sp,
                    textAlign = TextAlign.Center,
                )
                // The Universal Apps' sign-off (James, 2026-12-18), as SDK WelcomeCard `signOff`.
                Text(
                    "All free of charge. All free of ads.\nLove, UNI·SIM",
                    color = Color.White,
                    fontSize = 16.sp,
                    lineHeight = 22.sp,
                    textAlign = TextAlign.Center,
                )
                Text(
                    "Tap anywhere to start",
                    color = Color.White.copy(alpha = 0.85f),
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
            IconButton(onClick = onClose, modifier = Modifier.align(Alignment.TopEnd).padding(4.dp)) {
                Icon(painterResource(R.drawable.sym_close), contentDescription = "Close the welcome", tint = Color.White)
            }
        }
    }
}
