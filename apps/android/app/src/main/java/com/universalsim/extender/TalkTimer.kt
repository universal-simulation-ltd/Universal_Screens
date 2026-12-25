package com.universalsim.extender

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.widget.NumberPicker
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.delay

/**
 * How long is left of a talk, in the Clicker. Kept as the time it ends rather
 * than a count, so it is still right after a dropped connection or the app
 * closing. Matches the iPhone's `TalkTimer`.
 */
data class TalkTimer(
    val minutes: Int = 20,
    /** When it runs out, by the clock; null while it is not running. */
    val endsAt: Long? = null,
    /** What is left while it is not running. Below zero is time over. */
    val leftMs: Long = minutes * MINUTE,
) {
    val running get() = endsAt != null
    /** Never started, or put back to its full length. */
    val fresh get() = !running && leftMs == minutes * MINUTE

    fun left(now: Long) = endsAt?.let { it - now } ?: leftMs
    fun started(now: Long) = if (running) this else copy(endsAt = now + leftMs)
    fun paused(now: Long) = copy(endsAt = null, leftMs = left(now))
    fun reset() = TalkTimer(minutes)

    /**
     * How many times to buzz, going from [before] left to [after] left: once at
     * five minutes, twice at one, three times at the end. A mark the talk
     * started at or below is not one it reached.
     */
    fun buzzes(before: Long, after: Long): Int = when {
        before > 0 && after <= 0 -> 3
        before > MINUTE && after <= MINUTE -> 2
        before > 5 * MINUTE && after <= 5 * MINUTE -> 1
        else -> 0
    }

    companion object {
        const val MINUTE = 60_000L
        const val LONGEST = 180

        /** "19:59", "1:05:00", and "+0:12" once it is over. */
        fun text(leftMs: Long): String {
            // Rounded up, so a full 20 minutes reads 20:00 and 0:00 means none left.
            val s = if (leftMs >= 0) (leftMs + 999) / 1000 else -leftMs / 1000
            val body = if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60)
            else "%d:%02d".format(s / 60, s % 60)
            return if (leftMs < 0 && s > 0) "+$body" else body
        }

        private fun prefs(context: Context) = context.getSharedPreferences("talkTimer", Context.MODE_PRIVATE)

        fun load(context: Context): TalkTimer {
            val p = prefs(context)
            val minutes = p.getInt("minutes", 20).coerceIn(1, LONGEST)
            return TalkTimer(
                minutes,
                p.getLong("endsAt", 0).takeIf { it > 0 },
                p.getLong("leftMs", minutes * MINUTE),
            )
        }

        fun save(context: Context, timer: TalkTimer) {
            prefs(context).edit()
                .putInt("minutes", timer.minutes)
                .putLong("endsAt", timer.endsAt ?: 0)
                .putLong("leftMs", timer.leftMs)
                .apply()
        }
    }
}

/** The timer's row in the Clicker: the time left (a tap sets the length), Start and Reset. */
@Composable
fun TalkTimerRow(enabled: Boolean) {
    val context = LocalContext.current
    var timer by remember { mutableStateOf(TalkTimer.load(context)) }
    var left by remember { mutableLongStateOf(timer.left(System.currentTimeMillis())) }
    var choosing by remember { mutableStateOf(false) }

    fun set(next: TalkTimer) {
        timer = next
        left = next.left(System.currentTimeMillis())
        TalkTimer.save(context, next)
    }

    LaunchedEffect(timer) {
        while (timer.running) {
            val now = timer.left(System.currentTimeMillis())
            timer.buzzes(left, now).let { if (it > 0) buzz(context, it) }
            left = now
            delay(200)
        }
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            TalkTimer.text(left),
            style = MaterialTheme.typography.headlineMedium.copy(fontFeatureSettings = "tnum"),
            color = if (left <= 0) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onBackground,
            modifier = Modifier
                .clickable(enabled = enabled && !timer.running, onClickLabel = "Set the length of the talk") {
                    choosing = true
                }
                .heightIn(min = 48.dp)
                .padding(horizontal = 8.dp, vertical = 6.dp),
        )
        Button(
            onClick = {
                val now = System.currentTimeMillis()
                set(if (timer.running) timer.paused(now) else timer.started(now))
            },
            enabled = enabled,
        ) { Text(if (timer.running) "Pause" else "Start", Modifier.semantics { contentDescription = if (timer.running) "Pause timer" else "Start timer" }) }
        if (!timer.fresh) TextButton(onClick = { set(timer.reset()) }, enabled = enabled) { Text("Reset") }
    }

    if (choosing) {
        var minutes by remember { mutableIntStateOf(timer.minutes) }
        AlertDialog(
            onDismissRequest = { choosing = false },
            title = { Text("Length in minutes") },
            text = {
                AndroidView(
                    factory = { ctx ->
                        NumberPicker(ctx).apply {
                            minValue = 1
                            maxValue = TalkTimer.LONGEST
                            wrapSelectorWheel = false
                            // The wheel only: a typed number counts only once its field loses focus.
                            descendantFocusability = NumberPicker.FOCUS_BLOCK_DESCENDANTS
                            value = minutes
                            setOnValueChangedListener { _, _, chosen -> minutes = chosen }
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(onClick = { choosing = false; set(TalkTimer(minutes)) }) { Text("Set") }
            },
            dismissButton = { TextButton(onClick = { choosing = false }) { Text("Cancel") } },
        )
    }
}

private fun buzz(context: Context, times: Int) {
    @Suppress("DEPRECATION") // VibratorManager is API 31 and up; this still works there.
    val vibrator = context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator ?: return
    // Wait, buzz, wait, buzz…
    val pattern = LongArray(times * 2) { if (it % 2 == 1) 400L else if (it == 0) 0L else 250L }
    if (Build.VERSION.SDK_INT >= 26) {
        vibrator.vibrate(VibrationEffect.createWaveform(pattern, -1))
    } else {
        @Suppress("DEPRECATION")
        vibrator.vibrate(pattern, -1)
    }
}
