package com.universalsim.extender

import androidx.compose.ui.geometry.Rect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.concurrent.thread

/**
 * Kotlin-friendly wrapper around a native session handle. Owns the event-pump
 * thread (for the video modes) and exposes input helpers (for all modes).
 *
 * Construct with [connect] off the main thread — it does blocking network I/O.
 */
class ExtenderSession private constructor(private var handle: Long) : InputTarget {

    /** Sink for downstream stream events, driven on the pump thread. */
    interface FrameSink {
        fun onStart(width: Int, height: Int, codec: Int, csd: ByteArray)
        fun onFrame(data: ByteArray, keyframe: Boolean, ptsValue: Long)
        /**
         * A still JPEG slide preview (clicker mode); default no-op for video sinks.
         * [slot] is the slide's offset from the current position: 0 = current,
         * -1 = previous, +1 = next. [jpeg] is empty when there's no slide there.
         */
        fun onSnapshot(width: Int, height: Int, slot: Int, jpeg: ByteArray) {}
        /** The host's identity (OS tag + machine name); default no-op. */
        fun onHostInfo(os: String, name: String) {}
        /** The host's open windows as (id, title) pairs (for the focus picker). */
        fun onWindowList(windows: List<Pair<Long, String>>) {}
        /** Where typing lands on the computer (0..1 of the picture), or null when
         *  it isn't known (hosts from protocol v11 on). */
        fun onFocus(field: Rect?) {}
        /** A click put the cursor in a text field on the computer: bring up the
         *  keyboard (hosts from protocol v12 on). */
        fun onOpenKeyboard() {}
        /** The host puts its pointer where an absolute move says, so a tap can
         *  click where the finger is (hosts from protocol v13 on). */
        fun onPointerFollowsTaps() {}
        fun onEnded()
    }

    @Volatile private var pumping = false
    private var pump: Thread? = null

    /** The computer went away. Compose state, set by the pump, so a mode must
     *  start one for this to be known. */
    var ended by mutableStateOf(false)
        private set

    companion object {
        /** Four little-endian u16s, x y w h in 1/65535ths of the picture; no size
         *  (or anything malformed) = not known. */
        fun parseFocus(data: ByteArray?): Rect? {
            if (data == null || data.size != 8) return null
            val v = List(4) { i ->
                ((data[i * 2].toInt() and 0xFF) or ((data[i * 2 + 1].toInt() and 0xFF) shl 8)) / 65535f
            }
            return if (v[2] > 0f && v[3] > 0f) Rect(v[0], v[1], v[0] + v[2], v[1] + v[3]) else null
        }

        const val MODE_VIRTUAL = 0
        const val MODE_MIRROR = 1
        const val MODE_CONTROL_ONLY = 2 // input only, no video (clicker)

        /** Blocking connect: the session, or why there is none. Call off the main thread.
         *  [deviceName] labels the screen this phone adds on the host ("" = default). */
        fun connect(addr: String, width: Int, height: Int, captureMode: Int, pin: Int = 0, deviceName: String = ""): Outcome {
            val handle = ExtenderNative.nativeConnect(addr, width, height, captureMode, pin, deviceName)
            if (handle != 0L) return Outcome(ExtenderSession(handle), null)
            // ⚠️ Read straight away, on this same thread: the core keeps the
            // reason per thread, so an overlapping attempt can't swap it.
            val failure = ConnectFailure(
                ConnectProblem.from(ExtenderNative.nativeLastConnectProblem()),
                ExtenderNative.nativeLastConnectWaitSeconds(),
            )
            return Outcome(null, failure)
        }
    }

    /** A connect's result: [session] when it worked, else [failure] says why. */
    class Outcome(val session: ExtenderSession?, val failure: ConnectFailure?)

    /** Pump downstream events to [sink] on a background thread. */
    fun startPump(sink: FrameSink) {
        if (pumping || handle == 0L) return
        pumping = true
        pump = thread(name = "extender-pump") {
            while (pumping) {
                when (ExtenderNative.nativeNextEvent(handle)) {
                    0 -> sink.onStart(
                        ExtenderNative.nativeEventWidth(handle),
                        ExtenderNative.nativeEventHeight(handle),
                        ExtenderNative.nativeEventCodec(handle),
                        ExtenderNative.nativeEventData(handle) ?: ByteArray(0),
                    )
                    1 -> sink.onFrame(
                        ExtenderNative.nativeEventData(handle) ?: ByteArray(0),
                        ExtenderNative.nativeEventKeyframe(handle),
                        ExtenderNative.nativeEventPts(handle),
                    )
                    2 -> sink.onSnapshot(
                        ExtenderNative.nativeEventWidth(handle),
                        ExtenderNative.nativeEventHeight(handle),
                        ExtenderNative.nativeEventCodec(handle), // codec field carries the slot
                        ExtenderNative.nativeEventData(handle) ?: ByteArray(0),
                    )
                    3 -> {
                        // HostInfo payload is UTF-8 "os\nname".
                        val parts = String(ExtenderNative.nativeEventData(handle) ?: ByteArray(0))
                            .split("\n", limit = 2)
                        sink.onHostInfo(parts.getOrElse(0) { "" }, parts.getOrElse(1) { "" })
                    }
                    4 -> {
                        // WindowList payload is one "id\ttitle" line per window.
                        val text = String(ExtenderNative.nativeEventData(handle) ?: ByteArray(0))
                        val windows = if (text.isEmpty()) emptyList() else text.split("\n").mapNotNull { line ->
                            val tab = line.indexOf('\t')
                            val id = if (tab > 0) line.substring(0, tab).toLongOrNull() else null
                            if (id == null) null else id to line.substring(tab + 1)
                        }
                        sink.onWindowList(windows)
                    }
                    5 -> sink.onFocus(parseFocus(ExtenderNative.nativeEventData(handle)))
                    6 -> sink.onOpenKeyboard()
                    7 -> sink.onPointerFollowsTaps()
                    else -> {
                        pumping = false
                        ended = true
                        sink.onEnded()
                    }
                }
            }
        }
    }

    // ---- input ----

    /** A key tap: down then up. The clicker's workhorse. */
    override fun tapKey(hid: Int) {
        if (handle == 0L) return
        ExtenderNative.nativeSendKey(handle, hid, true)
        ExtenderNative.nativeSendKey(handle, hid, false)
    }

    /** A tap of [hid] with [modifiers] held around it, so nothing stays down between keys. */
    fun tapKey(hid: Int, modifiers: List<Int>) {
        modifiers.forEach { sendKey(it, true) }
        tapKey(hid)
        modifiers.reversed().forEach { sendKey(it, false) }
    }

    fun sendKey(hid: Int, pressed: Boolean) = ifLive { ExtenderNative.nativeSendKey(handle, hid, pressed) }
    override fun sendMouseMoveRelative(dx: Float, dy: Float) = ifLive { ExtenderNative.nativeSendMouseMoveRelative(handle, dx, dy) }
    /** The pointer to [x], [y], each 0..1 across the streamed picture. */
    fun sendMouseMove(x: Float, y: Float) = ifLive { ExtenderNative.nativeSendMouseMove(handle, x, y) }
    /** [button]: 0 = left, 1 = right, 2 = middle. */
    override fun sendMouseButton(button: Int, pressed: Boolean) = ifLive { ExtenderNative.nativeSendMouseButton(handle, button, pressed) }
    fun sendTouch(id: Int, phase: Int, x: Float, y: Float) = ifLive { ExtenderNative.nativeSendTouch(handle, id, phase, x, y) }
    fun sendSecondaryClick(x: Float, y: Float) = ifLive { ExtenderNative.nativeSendSecondaryClick(handle, x, y) }
    override fun sendScroll(dx: Float, dy: Float) = ifLive { ExtenderNative.nativeSendScroll(handle, dx, dy) }
    fun sendText(text: String) = ifLive { ExtenderNative.nativeSendText(handle, text) }
    /** Ask the host to pre-scan the deck so it can preview the next slide. */
    fun scanDeck() = ifLive { ExtenderNative.nativeScanDeck(handle) }
    /** Ask the host to (re)send its open-window list. */
    fun listWindows() = ifLive { ExtenderNative.nativeListWindows(handle) }
    /** Bring the host window with [id] to the foreground; [startShow] also starts its slideshow. */
    fun focusWindow(id: Long, startShow: Boolean) = ifLive { ExtenderNative.nativeFocusWindow(handle, id, startShow) }

    private inline fun ifLive(block: () -> Unit) {
        if (handle != 0L) block()
    }

    fun close() {
        pumping = false
        pump?.join(500)
        pump = null
        if (handle != 0L) {
            ExtenderNative.nativeFree(handle)
            handle = 0L
        }
    }
}
