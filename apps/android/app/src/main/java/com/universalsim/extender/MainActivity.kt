package com.universalsim.extender

import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.app.Activity
import android.view.WindowManager
import android.os.Bundle
import android.provider.Settings
import android.graphics.SurfaceTexture
import android.view.HapticFeedbackConstants
import android.view.Surface
import android.view.TextureView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.enableEdgeToEdge
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Rect
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.navigationBarsPadding
import kotlin.math.abs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import androidx.compose.ui.viewinterop.AndroidView
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlin.concurrent.thread

/** The three ways to use the app; they differ only in UI + whether they stream. */
enum class Mode { FULL_CONTROL, VIEWER, CLICKER, TRACKPAD, SECOND_SCREEN }

/** Where a connection attempt has got to. Drives the full-screen feedback shown
 *  between tapping Connect and either landing in a mode or coming back home. */
enum class ConnectPhase { IDLE, CONNECTING, CONNECTED, FAILED }

/** The least time "Connecting…" stays up. A host that refuses at once (wrong PIN,
 *  nothing listening) would otherwise flash the whole attempt past in a frame or
 *  two, which is what made a failure so easy to miss. */
private const val MIN_CONNECTING_MS = 1200L

/** How long "Connected" is held before the mode's own UI takes over. */
private const val CONNECTED_HOLD_MS = 1100L

/** A connection target decoded from a scanned QR or a deep link (App Link). */
data class ConnectPayload(
    val addr: String,    // "ip:port"
    val pin: Int,
    val ssid: String?,
    val pass: String?,
    val auth: String,
)

/**
 * Parse any of the host's connect payloads into a [ConnectPayload], or null if the
 * text isn't a recognised connect code. These shapes are accepted:
 *
 *  • `https://opensource.unisim.co.uk/screens/connect?host=&port=&pin=#ssid=&auth=&pass=`
 *    — the App-Link URL the host now encodes. Host + PIN are in the query; any
 *    Wi-Fi credentials ride in the fragment (kept client-side by browsers, so a
 *    plain camera that lands on the web page never leaks the password to the
 *    server). Both query and fragment are read here.
 *  • `https://…/screens/connect?host=&port=#pin=&ssid=&auth=&pass=` — the same
 *    with the PIN in the fragment too, where the server never sees it. Hosts
 *    don't send this yet; every build since June 2026 reads it. ⚠️ Keep reading
 *    both: hosts people already have go on sending the form above.
 *  • `unisimscreens://connect?host=&port=&pin=&ssid=&pass=&auth=` — the legacy
 *    custom scheme (older hosts), everything in the query.
 *  • `ip:port?pin=NNNN` — the older bare host QR.
 */
fun parseConnectPayload(text: String): ConnectPayload? {
    val t = text.trim()
    val isHttps = t.startsWith("https://", ignoreCase = true)
    if (isHttps || t.startsWith("unisimscreens://", ignoreCase = true)) {
        val uri = Uri.parse(t)
        // For https, only `…/screens/connect` is a connect code (not the marketing
        // `/screens` page, which also opens the app via the same App-Link filter).
        if (isHttps && uri.path?.startsWith("/screens/connect") != true) return null
        val p = uriParams(uri)
        val host = p["host"].orEmpty()
        if (host.isEmpty()) return null
        return ConnectPayload(
            addr = "$host:${p["port"] ?: "9000"}",
            pin = p["pin"]?.filter { it.isDigit() }?.toIntOrNull() ?: 0,
            ssid = p["ssid"]?.takeIf { it.isNotEmpty() },
            pass = p["pass"]?.takeIf { it.isNotEmpty() },
            auth = p["auth"] ?: "WPA",
        )
    }
    // Bare "ip:port?pin=NNNN" host QR.
    val q = t.indexOf("?pin=")
    if (q >= 0) {
        return ConnectPayload(
            addr = t.substring(0, q),
            pin = t.substring(q + 5).filter { it.isDigit() }.toIntOrNull() ?: 0,
            ssid = null, pass = null, auth = "WPA",
        )
    }
    return null
}

/**
 * Extract a "cast to a browser" pairing code from a connect URL, or null. The
 * receiver page's QR encodes `…/screens/connect?code=<CODE>&role=sender`; the
 * legacy `unisimscreens://connect?code=…` scheme is also accepted. A code is
 * 4–8 letters/digits and routes to the cast flow (no host/Wi-Fi involved).
 */
fun parseRoomCode(text: String): String? {
    val t = text.trim()
    val isHttps = t.startsWith("https://", ignoreCase = true)
    if (!isHttps && !t.startsWith("unisimscreens://", ignoreCase = true)) return null
    val uri = Uri.parse(t)
    if (isHttps && uri.path?.startsWith("/screens/connect") != true) return null
    val code = uriParams(uri)["code"]?.uppercase() ?: return null
    return if (code.matches(Regex("^[A-Z0-9]{4,8}$"))) code else null
}

/** Merge a URI's query params with any `k=v&k=v` in its fragment (query wins). The
 *  connect URL keeps Wi-Fi creds in the fragment, and may keep the PIN there, so
 *  we re-parse it as a query. */
private fun uriParams(uri: Uri): Map<String, String> {
    val out = HashMap<String, String>()
    uri.encodedFragment?.let { frag ->
        val f = Uri.parse("x://x?$frag")
        for (k in f.queryParameterNames) f.getQueryParameter(k)?.let { out[k] = it }
    }
    for (k in uri.queryParameterNames) uri.getQueryParameter(k)?.let { out[k] = it }
    return out
}

/**
 * Act on a decoded [payload]: if it carries Wi-Fi creds (and the OS supports
 * app-initiated joins) join that network first, then hand (addr, pin) to [onReady]
 * to pick a mode. [onStatus] surfaces the "Joining…" / failure line (null clears it).
 * Shared by the in-app scanner and the App-Link deep-link path.
 */
fun handleConnectPayload(
    context: Context,
    payload: ConnectPayload,
    onStatus: (String?) -> Unit,
    onReady: (String, Int) -> Unit,
) {
    val ssid = payload.ssid
    if (!ssid.isNullOrEmpty() && WifiConnect.isSupported()) {
        onStatus("Joining “$ssid”…")
        WifiConnect.join(context, ssid, payload.pass, payload.auth) { ok ->
            onStatus(if (ok) null else "Couldn't join Wi-Fi — join it manually, then connect.")
            if (ok) onReady(payload.addr, payload.pin) // joined → choose a mode
        }
    } else {
        // Already on the network (or Android < 10): go straight to mode pick.
        onReady(payload.addr, payload.pin)
    }
}

class MainActivity : ComponentActivity() {
    // The deep link the app was opened with — a scanned `…/screens/connect` App
    // Link (or the legacy `unisimscreens://` scheme). Consumed once by AppRoot,
    // which then resets it to null. Held as Compose state so onNewIntent (the app
    // was already open) recomposes and connects too.
    private val deepLink = mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Where the pairing keys live, so a computer this phone has paired with
        // reconnects without its code. The Rust side cannot find this folder by
        // itself on Android; without the call it simply asks for the code each time.
        ExtenderNative.nativeSetPairingDir(filesDir.absolutePath)
        deepLink.value = intent?.dataString
        // Edge to edge, as the iPhone app: the suite bar's white runs up under the
        // status bar instead of a grey system strip (UniversalScreensTheme sets
        // the bar icons' colour from the app's own Appearance).
        enableEdgeToEdge()
        setContent {
            val link by deepLink
            UniversalScreensTheme {
                // The grouped grey page the white cards sit on (iOS
                // systemGroupedBackground), not Surface's default white.
                Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    // The welcome card, once to everyone (WelcomeCard.kt).
                    var showWelcome by remember { mutableStateOf(!Welcome.seen(this@MainActivity)) }
                    // A connect link waits until the card is closed. Opened underneath
                    // it, the mode picker would be the newer screen, and Back would
                    // close the picker, unseen, before the card.
                    AppRoot(deepLink = link.takeUnless { showWelcome }, onDeepLinkHandled = { deepLink.value = null })
                    if (showWelcome) WelcomeCard(onClose = { Welcome.markSeen(this@MainActivity); showWelcome = false })
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        deepLink.value = intent.dataString
    }
}

@Composable
fun AppRoot(deepLink: String? = null, onDeepLinkHandled: () -> Unit = {}) {
    val context = LocalContext.current
    var session by remember { mutableStateOf<ExtenderSession?>(null) }
    var mode by remember { mutableStateOf(Mode.CLICKER) }
    var currentAddr by remember { mutableStateOf("") }
    var currentPin by remember { mutableStateOf(0) }
    var status by remember { mutableStateOf("") }
    // Why the last attempt failed, for the failure screen's explanation.
    var failure by remember { mutableStateOf<ConnectFailure?>(null) }
    // Credentials gathered (addr, pin) and awaiting a mode choice; null = not picking.
    var pending by remember { mutableStateOf<Pair<String, Int>?>(null) }
    // Where the current attempt is: IDLE (no feedback), CONNECTING (the spinner),
    // CONNECTED (the tick, held for a beat), FAILED (the cross, until dismissed).
    var phase by remember { mutableStateOf(ConnectPhase.IDLE) }
    // Whether the last attempt asked to remember its mode, so "Try again" on the
    // failure screen can repeat it exactly without re-scanning or re-picking.
    var lastRememberMode by remember { mutableStateOf(true) }
    // Bumped whenever a connect attempt starts, is cancelled, or is superseded. A
    // background connect stamps the value it began with and, when it returns, drops
    // its result if the value has since moved on — so tapping Cancel (or starting a
    // newer attempt) abandons a still-in-flight connect and closes any late session.
    var attempt by remember { mutableStateOf(0) }
    // Non-null when "casting to a browser": the rendezvous code we're paired on.
    // Takes over the whole UI (CastFlow) and is independent of the host session.
    var castCode by remember { mutableStateOf<String?>(null) }
    // Tune this app (TuneApp.kt): every setting, opened from the home screen.
    var tuneOpen by remember { mutableStateOf(false) }

    // A deep link (scanned `…/screens/connect` App Link, or the legacy
    // `unisimscreens://` scheme) opens us straight here: parse it, optionally join
    // the host's Wi-Fi, then jump to the mode picker — the same path as an in-app
    // scan. Consumed once (onDeepLinkHandled resets it).
    LaunchedEffect(deepLink) {
        val link = deepLink ?: return@LaunchedEffect
        onDeepLinkHandled()
        // A "cast to a browser" code (…/screens/connect?code=…) routes to the
        // rendezvous flow instead of a host connection.
        parseRoomCode(link)?.let { castCode = it; return@LaunchedEffect }
        val payload = parseConnectPayload(link) ?: return@LaunchedEffect
        handleConnectPayload(
            context,
            payload,
            onStatus = { status = it ?: "" },
            onReady = { addr, pin -> pending = addr to pin },
        )
    }

    // chosenMode + whether to remember it for this host (so saved rows can skip
    // the picker next time). When `remember` is false we still save the host for
    // quick reconnect, but with no mode — tapping it re-asks.
    val doConnect: (String, Mode, Int, Boolean) -> Unit = { addr, chosenMode, pin, rememberMode ->
        mode = chosenMode
        currentAddr = addr
        currentPin = pin
        lastRememberMode = rememberMode
        phase = ConnectPhase.CONNECTING
        status = ""
        attempt += 1
        val myAttempt = attempt
        // Clicker/Trackpad need no video; Second screen extends (virtual display);
        // the rest mirror the primary.
        val capture = when (chosenMode) {
            Mode.CLICKER, Mode.TRACKPAD -> ExtenderSession.MODE_CONTROL_ONLY
            Mode.SECOND_SCREEN -> ExtenderSession.MODE_VIRTUAL
            else -> ExtenderSession.MODE_MIRROR
        }
        // The screen this phone adds on the host is labelled with this name (parity
        // with the iOS client); read before the thread so it's off the gesture path.
        val deviceName = ConnectionStore.loadDeviceName(context)
        val startedAt = System.currentTimeMillis()
        thread {
            // Width/height advertise the phone panel; the host mirrors at its own
            // native size, so exact values here are not critical.
            val outcome = ExtenderSession.connect(addr, 1920, 1080, capture, pin, deviceName)
            val s = outcome.session
            // Hold "Connecting…" for a beat before showing the verdict, so both
            // verdicts are legible however fast the answer came back.
            val remaining = MIN_CONNECTING_MS - (System.currentTimeMillis() - startedAt)
            if (remaining > 0) Thread.sleep(remaining)
            runOnUi {
                // Cancelled or superseded while connecting → drop this session so a
                // late-arriving connection never hijacks the UI (and its socket is
                // closed rather than leaked).
                if (myAttempt != attempt) {
                    s?.close()
                    return@runOnUi
                }
                if (s != null) {
                    // Remember the host for quick reconnect; store the mode only if
                    // the user asked to. OS/name fill in once HostInfo arrives.
                    ConnectionStore.remember(context, addr, if (rememberMode) chosenMode.name else "", pin)
                    // Signed in with sync on, this machine is the account's
                    // too. No-op otherwise, and the PIN is never part of it
                    // (Account.kt).
                    accountScope.launch { Account.remember(context, addr) }
                }
                session = s
                failure = outcome.failure
                // The verdict is a screen of its own now, not a line of small text
                // on the home page that an attempt could scroll straight past.
                phase = if (s != null) ConnectPhase.CONNECTED else ConnectPhase.FAILED
            }
        }
    }

    // "Connected" is a confirmation, not a resting state: hold it for a beat, then
    // fall to IDLE, which uncovers the mode's own UI (the clicker's buttons, the
    // trackpad, the stream) already composed underneath it.
    LaunchedEffect(phase) {
        if (phase == ConnectPhase.CONNECTED) {
            delay(CONNECTED_HOLD_MS)
            if (phase == ConnectPhase.CONNECTED) phase = ConnectPhase.IDLE
        }
    }

    val live = session

    // The Universal Apps bar sits above the pre-session screens (landing, mode
    // picker, connect feedback) and NOT over a live session or a cast.
    //
    // ⚠️ This mirrors the browser client's `body.in-session { display: none }`
    // rule, and for the same reason it gives: a streaming session owns the whole
    // viewport and suite chrome has no business over a full-screen remote
    // desktop. Those screens draw their own top bar (mode chip + Disconnect),
    // which the streaming modes hide on tap, and CastFlow takes over entirely.
    val showSuiteBar = castCode == null && live == null

    // Edge to edge (MainActivity): a streaming session's picture runs under the
    // system bars; every other screen keeps clear of the navigation bar.
    val fullBleed = live != null &&
        (mode == Mode.VIEWER || mode == Mode.FULL_CONTROL || mode == Mode.SECOND_SCREEN)
    Column(modifier = Modifier.fillMaxSize()) {
        if (showSuiteBar) SuiteBar()
        Box(modifier = Modifier.weight(1f).then(if (fullBleed) Modifier else Modifier.navigationBarsPadding())) {
            when {
                // "Cast to a browser" takes over the whole UI while active.
                castCode != null -> CastFlow(code = castCode!!, onExit = { castCode = null })
                live != null -> {
                    KeepScreenOn(!live.ended)
                    // In the streaming modes, tapping the video hides the top bar so the
                    // picture can fill the screen; tap again to bring it back.
                    val streaming =
                        mode == Mode.VIEWER || mode == Mode.FULL_CONTROL || mode == Mode.SECOND_SCREEN
                    var chrome by remember(live) { mutableStateOf(true) }

                    // The one way out of a session: the Disconnect button and the
                    // system Back button (once confirmed) both end it here.
                    val endSession = {
                        live.close()
                        session = null
                    }
                    // Back asks before ending a session that is still running, so a
                    // stray press cannot drop a presentation. Once the computer has
                    // gone there is nothing to lose, and Back simply leaves.
                    var confirmEnd by remember(live) { mutableStateOf(false) }
                    BackHandler { if (live.ended) endSession() else confirmEnd = true }
                    if (confirmEnd) EndSessionDialog(onEnd = { confirmEnd = false; endSession() }, onCancel = { confirmEnd = false })

                    // Top bar (current mode + Disconnect). For streaming modes it floats as
                    // a translucent gradient overlay over the video (matching the iPhone /
                    // web viewer) so the picture keeps the full height; for the control
                    // modes (Clicker / Trackpad) it sits above the content in normal flow.
                    val topBar: @Composable (Boolean) -> Unit = { overlay ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .then(
                                    if (overlay)
                                        Modifier.background(
                                            Brush.verticalGradient(
                                                listOf(Color.Black.copy(alpha = 0.55f), Color.Transparent),
                                            ),
                                        )
                                    else Modifier,
                                )
                                .statusBarsPadding()
                                .padding(8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            // Tap the mode chip to go back and pick a different one for this host.
                            ModeChip(mode, onClick = {
                                live.close()
                                session = null
                                pending = currentAddr to currentPin
                            })
                            DisconnectButton(onClick = endSession)
                        }
                    }

                    // The mode's UI is composed straight away (so a stream starts decoding
                    // on its first keyframe), with the "Connected" confirmation laid over
                    // the top of it for its brief hold.
                    Box(modifier = Modifier.fillMaxSize()) {
                        if (streaming) {
                            Box(modifier = Modifier.fillMaxSize()) {
                                when (mode) {
                                    Mode.VIEWER, Mode.SECOND_SCREEN ->
                                        StreamScreen(live, currentAddr, forwardInput = false) { chrome = !chrome }
                                    Mode.FULL_CONTROL ->
                                        StreamScreen(live, currentAddr, forwardInput = true) { chrome = !chrome }
                                    else -> {}
                                }
                                if (chrome) {
                                    Box(modifier = Modifier.align(Alignment.TopCenter).fillMaxWidth()) {
                                        topBar(true)
                                    }
                                }
                            }
                        } else {
                            Column(modifier = Modifier.fillMaxSize()) {
                                topBar(false)
                                when (mode) {
                                    Mode.CLICKER -> ClickerScreen(live, currentAddr)
                                    Mode.TRACKPAD -> {
                                        // Nothing to show from the computer here; the
                                        // pump is what notices it go.
                                        LaunchedEffect(live) {
                                            live.startPump(object : ExtenderSession.FrameSink {
                                                override fun onStart(width: Int, height: Int, codec: Int, csd: ByteArray) {}
                                                override fun onFrame(data: ByteArray, keyframe: Boolean, ptsValue: Long) {}
                                                override fun onEnded() {}
                                            })
                                        }
                                        TrackpadScreen(live)
                                    }
                                    else -> {}
                                }
                            }
                        }
                        if (phase == ConnectPhase.CONNECTED) {
                            ConnectionStatusScreen(ConnectPhase.CONNECTED, currentAddr, mode)
                        }
                    }
                }
                // Connecting: a dedicated animated screen (don't flash the home page), with
                // a Cancel to back out if it's taking too long.
                phase == ConnectPhase.CONNECTING -> {
                    // Abandon the in-flight attempt (its result is discarded when it
                    // returns) and drop back to the connect screen. The Cancel button
                    // and the system Back button both come here.
                    val cancelConnect = {
                        attempt += 1
                        phase = ConnectPhase.IDLE
                        status = ""
                    }
                    BackHandler(onBack = cancelConnect)
                    ConnectionStatusScreen(
                        phase = ConnectPhase.CONNECTING,
                        addr = currentAddr,
                        mode = mode,
                        onCancel = cancelConnect,
                    )
                }
                // Failed: the same full screen, saying so plainly, and it stays until the
                // user picks — retry the very same attempt, or go back home.
                phase == ConnectPhase.FAILED -> {
                    // Back does what "Back to home" does.
                    BackHandler { phase = ConnectPhase.IDLE }
                    ConnectionStatusScreen(
                        phase = ConnectPhase.FAILED,
                        addr = currentAddr,
                        mode = mode,
                        failure = failure,
                        onRetry = { doConnect(currentAddr, mode, currentPin, lastRememberMode) },
                        onHome = { phase = ConnectPhase.IDLE },
                    )
                }
                // After address + PIN are gathered (scan or manual), pick what to do.
                pending != null -> {
                    val (pAddr, pPin) = pending!!
                    ModePickerScreen(
                        addr = pAddr,
                        onPick = { chosen, rememberMode ->
                            pending = null
                            doConnect(pAddr, chosen, pPin, rememberMode)
                        },
                        onBack = { pending = null },
                    )
                }
                tuneOpen -> TuneScreen(onClose = { tuneOpen = false })
                else -> {
                    ConnectScreen(
                        status = status,
                        onPrepare = { addr, pin -> pending = addr to pin },
                        onConnect = { addr, m, pin -> doConnect(addr, m, pin, true) },
                        onCast = { code -> castCode = code },
                        onOpenTune = { tuneOpen = true },
                    )
                }
            }
        }
    }
}

/**
 * Hold off the screen timeout while [on]: this phone is driving or showing another
 * screen, and a clicker can go many minutes between taps. It ends when this leaves
 * the screen, and Android ignores it while the app is in the background.
 *
 * ⚠️ The window's own flag, not `View.keepScreenOn`: once the app had been to the
 * background and back, clearing that one left the screen on (seen on Android 15).
 */
@Composable
private fun KeepScreenOn(on: Boolean) {
    val window = (LocalContext.current as? Activity)?.window ?: return
    DisposableEffect(window, on) {
        if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose { window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
    }
}

/** The current-mode chip in the connected header: an orange-tint capsule with the
 *  mode's emoji + label and a ▾, tapped to go back and re-pick. Mirrors the iOS
 *  `ConnectedHeader` chip. */
@Composable
private fun ModeChip(mode: Mode, onClick: () -> Unit) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(50),
        color = MaterialTheme.colorScheme.primaryContainer,
        contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(painterResource(mode.icon()), contentDescription = null, modifier = Modifier.size(18.dp))
            Text(mode.label(), style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold)
            Text("▾", fontWeight = FontWeight.Bold)
        }
    }
}

/** A destructive (red) Disconnect button, shared by the connected header and cast. */
@Composable
private fun DisconnectButton(onClick: () -> Unit) {
    Button(
        onClick = onClick,
        colors = ButtonDefaults.buttonColors(
            containerColor = MaterialTheme.colorScheme.error,
            contentColor = MaterialTheme.colorScheme.onError,
        ),
    ) { Text("Disconnect") }
}

/** "End this session?", asked when the system Back button is pressed during a
 *  live session or a cast. [onEnd] runs what the Disconnect button runs. */
@Composable
private fun EndSessionDialog(onEnd: () -> Unit, onCancel: () -> Unit) {
    val words = Messages.endSession(Knowledge.language(LocalContext.current))
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text(words.title) },
        confirmButton = { TextButton(onClick = onEnd) { Text(words.confirm) } },
        dismissButton = { TextButton(onClick = onCancel) { Text(words.cancel) } },
    )
}

/**
 * The whole story of a connection attempt, full screen: the app breathing under a
 * spinner while it tries, then a green tick ("Connected", held for a beat before
 * the mode takes over) or a red cross ("Connection failed", which stays put until
 * the user retries or goes home).
 *
 * It is one screen for all three so a failure lands exactly where the eye already
 * is. The old flow dropped straight back to the home page with "connection failed"
 * as a line of small text under the saved hosts, which was easy to miss entirely —
 * especially when a refused connection came back in a few milliseconds.
 *
 * [onCancel] backs out of a connect that's taking too long (e.g. the host is off
 * the network) instead of waiting out the timeout; [onRetry] repeats the same
 * attempt; [onHome] returns to the connect screen.
 */
@Composable
fun ConnectionStatusScreen(
    phase: ConnectPhase,
    addr: String,
    mode: Mode,
    failure: ConnectFailure? = null,
    onCancel: () -> Unit = {},
    onRetry: () -> Unit = {},
    onHome: () -> Unit = {},
) {
    // A failure is explained in the reader's language (Messages.kt), never in
    // the Rust core's own error text.
    val context = LocalContext.current
    val failureWords = remember(failure) { Messages.connectFailure(Knowledge.language(context), failure) }
    val failureButtons = remember(failure) { Messages.failureButtons(Knowledge.language(context)) }
    // A Surface (rather than a bare Column) both paints the backdrop opaque and
    // swallows touches, which matters for the "Connected" pass: the live mode UI
    // is composed underneath it and must not be tappable through the overlay.
    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            modifier = Modifier.fillMaxSize().padding(24.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            when (phase) {
                ConnectPhase.CONNECTING -> {
                    // A slow breathe on the logo, so the wait reads as something in
                    // progress at a glance, before the spinner is even noticed.
                    val pulse = rememberInfiniteTransition(label = "connecting")
                    val scale by pulse.animateFloat(
                        initialValue = 0.94f,
                        targetValue = 1.06f,
                        animationSpec = infiniteRepeatable(
                            animation = tween(900),
                            repeatMode = RepeatMode.Reverse,
                        ),
                        label = "logoPulse",
                    )
                    Image(
                        painter = painterResource(R.drawable.app_icon),
                        contentDescription = null,
                        modifier = Modifier
                            .size(88.dp)
                            .graphicsLayer { scaleX = scale; scaleY = scale }
                            .clip(RoundedCornerShape(20.dp)),
                    )
                    Spacer(Modifier.height(20.dp))
                    CircularProgressIndicator()
                }
                ConnectPhase.CONNECTED -> StatusBadge(
                    glyph = "✓",
                    color = MaterialTheme.colorScheme.tertiary,
                    contentColor = MaterialTheme.colorScheme.onTertiary,
                )
                ConnectPhase.FAILED -> FailureMark()
                ConnectPhase.IDLE -> {}
            }

            Spacer(Modifier.height(16.dp))
            Text(
                when (phase) {
                    ConnectPhase.CONNECTED -> "Connected"
                    ConnectPhase.FAILED -> failureWords.title
                    else -> "Connecting…"
                },
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
            )
            if (addr.isNotEmpty()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    addr,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (phase == ConnectPhase.CONNECTED) {
                Spacer(Modifier.height(6.dp))
                Text(
                    "Opening ${mode.label()}…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (phase == ConnectPhase.FAILED) {
                Spacer(Modifier.height(12.dp))
                Text(
                    failureWords.body,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }

            Spacer(Modifier.height(28.dp))
            when (phase) {
                ConnectPhase.CONNECTING -> OutlinedButton(onClick = onCancel) { Text("Cancel") }
                ConnectPhase.FAILED -> {
                    Button(onClick = onRetry, modifier = Modifier.fillMaxWidth()) { Text(failureButtons.retry) }
                    Spacer(Modifier.height(10.dp))
                    OutlinedButton(onClick = onHome, modifier = Modifier.fillMaxWidth()) {
                        Text(failureButtons.home)
                    }
                }
                else -> {}
            }
        }
    }
}

/** The round tick a success leads with; it pops in so the verdict registers as
 *  something that just happened rather than a screen that was always there.
 *  (A failure gets [FailureMark] instead — it has a sequence to play.) */
@Composable
private fun StatusBadge(glyph: String, color: Color, contentColor: Color) {
    var shown by remember { mutableStateOf(false) }
    val scale by animateFloatAsState(
        targetValue = if (shown) 1f else 0.5f,
        animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy),
        label = "badgePop",
    )
    LaunchedEffect(Unit) { shown = true }
    Box(
        modifier = Modifier
            .size(88.dp)
            .graphicsLayer { scaleX = scale; scaleY = scale }
            .clip(CircleShape)
            .background(color),
        contentAlignment = Alignment.Center,
    ) {
        Text(glyph, fontSize = 44.sp, color = contentColor)
    }
}

/**
 * A failure is PLAYED, not just labelled: the badge lands and shakes its head,
 * the cross draws itself stroke by stroke, and one ring leaves the badge and
 * dies — a signal sent out that nothing answered.
 *
 * With animations switched off system-wide the same final picture arrives at
 * once: cross fully drawn, no shake, no ring. Compose has no "reduce motion"
 * flag, so the signal is `ANIMATOR_DURATION_SCALE == 0` — what the developer
 * options toggle and the accessibility "remove animations" setting both write.
 */
@Composable
private fun FailureMark() {
    val context = LocalContext.current
    val animate = remember {
        Settings.Global.getFloat(
            context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f,
        ) != 0f
    }
    val error = MaterialTheme.colorScheme.error
    val onError = MaterialTheme.colorScheme.onError

    // One Animatable per strand of the sequence, run from a single effect so the
    // timings read in order. `drawn` spans BOTH diagonals (0-1 first, 1-2 second),
    // which is what makes them draw one after the other rather than together.
    val pop = remember { Animatable(if (animate) 0.5f else 1f) }
    val drawn = remember { Animatable(if (animate) 0f else 2f) }
    val ring = remember { Animatable(if (animate) 0f else 1f) }
    val shake = remember { Animatable(0f) }

    LaunchedEffect(Unit) {
        if (!animate) return@LaunchedEffect
        launch { pop.animateTo(1f, spring(dampingRatio = Spring.DampingRatioMediumBouncy)) }
        launch {
            delay(200)
            drawn.animateTo(2f, tween(360))
        }
        launch {
            delay(280)
            ring.animateTo(1f, tween(900))
        }
        launch {
            delay(320)
            // The "no" gesture: two decaying swings, in device-independent px so
            // it is the same throw on every screen density.
            for (x in listOf(-6f, 6f, -4f, 0f)) shake.animateTo(x, tween(90))
        }
    }

    Canvas(
        modifier = Modifier
            .size(88.dp)
            .graphicsLayer {
                scaleX = pop.value
                scaleY = pop.value
                translationX = shake.value * density
            },
    ) {
        val r = size.minDimension / 2f
        drawCircle(color = error, radius = r)
        if (ring.value < 1f) {
            drawCircle(
                color = error.copy(alpha = 0.6f * (1f - ring.value)),
                radius = r * (1f + ring.value * 1.1f),
                style = Stroke(width = 2.dp.toPx()),
            )
        }
        // Each diagonal runs corner to corner of the inset square; `drawn` picks
        // how much of each is on screen.
        val i = size.width * 0.30f
        val legWidth = 6.dp.toPx()
        fun leg(from: Offset, to: Offset, t: Float) {
            if (t <= 0f) return
            val end = Offset(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
            drawLine(onError, from, end, strokeWidth = legWidth, cap = StrokeCap.Round)
        }
        leg(Offset(i, i), Offset(size.width - i, size.height - i), drawn.value.coerceIn(0f, 1f))
        leg(Offset(size.width - i, i), Offset(i, size.height - i), (drawn.value - 1f).coerceIn(0f, 1f))
    }
}

@Composable
fun ConnectScreen(
    status: String,
    onPrepare: (addr: String, pin: Int) -> Unit,
    onConnect: (addr: String, mode: Mode, pin: Int) -> Unit,
    onCast: (String) -> Unit = {},
    onOpenTune: () -> Unit = {},
) {
    val context = LocalContext.current
    var addr by remember { mutableStateOf("127.0.0.1:9000") }
    var pin by remember { mutableStateOf("") }
    var saved by remember { mutableStateOf(ConnectionStore.load(context)) }
    var showHidden by remember { mutableStateOf(false) }
    var joinStatus by remember { mutableStateOf<String?>(null) }
    var showAdvanced by remember { mutableStateOf(false) }
    // "Cast to a browser": inline manual code entry under Advanced (the QR /
    // deep-link path skips this and casts straight away).
    var castDraft by remember { mutableStateOf("") }
    // Saved-host rename: the host being renamed (drives the dialog) + the draft.
    var renaming by remember { mutableStateOf<SavedConnection?>(null) }
    var renameDraft by remember { mutableStateOf("") }
    // The computers this phone holds a pairing with (by address): only their
    // rows offer "Forget this computer". Re-read with the list.
    var paired by remember { mutableStateOf(pairedHosts()) }
    // The saved host whose "Forget this computer" is awaiting confirmation.
    var forgetting by remember { mutableStateOf<SavedConnection?>(null) }
    fun reload() {
        saved = ConnectionStore.load(context)
        paired = pairedHosts()
    }

    // This phone's name, Appearance, Language, Universal ID, the saved-computers
    // file, the knowledge base and About moved to Tune this app (TuneApp.kt,
    // James, 2026-12-12); Advanced keeps only the manual ways to connect.

    // Nearby hosts, browsed over DNS-SD while this screen is visible. Tapping
    // one asks for the host's PIN (it's on the host under Or type it in — the QR
    // normally carries it, but there's no QR in this flow), then goes to the
    // usual mode picker.
    var nearby by remember { mutableStateOf<List<NearbyHost>>(emptyList()) }
    var nearbyTarget by remember { mutableStateOf<NearbyHost?>(null) }
    var nearbyPin by remember { mutableStateOf("") }
    DisposableEffect(Unit) {
        val discovery = NearbyDiscovery(context) { nearby = it }
        discovery.start()
        onDispose { discovery.stop() }
    }

    // Scan the host's Step-2 QR. It now encodes an https `…/screens/connect` URL
    // (a plain phone camera lands on a help page; the app deep-links straight in),
    // but the parser also still accepts the legacy `unisimscreens://connect?…`
    // scheme and the bare `ip:port?pin=NNNN` host QR — see [parseConnectPayload].
    val scanLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
        val text = result.contents ?: return@rememberLauncherForActivityResult
        // A receiver's "cast" code routes to the browser-cast flow.
        parseRoomCode(text)?.let { onCast(it); return@rememberLauncherForActivityResult }
        val payload = parseConnectPayload(text)
        if (payload != null) {
            addr = payload.addr
            pin = payload.pin.toString().padStart(4, '0')
            handleConnectPayload(
                context,
                payload,
                onStatus = { joinStatus = it },
                onReady = { a, p -> onPrepare(a, p) },
            )
        } else {
            // Not a recognised connect code — drop the raw text into the address box.
            addr = text
        }
    }

    val startScan: () -> Unit = {
        val options = ScanOptions()
            .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            // The prompt/caption is drawn by PortraitCaptureActivity's overlay, so
            // leave zxing's own status text empty (its view is hidden anyway).
            .setPrompt("")
            .setBeepEnabled(false)
            .setOrientationLocked(false)
            .setCaptureActivity(PortraitCaptureActivity::class.java)
        scanLauncher.launch(options)
    }

    val visible = saved.filter { showHidden || !it.hidden }.sortedByDescending { it.lastConnected }
    // A Nearby computer that is already saved is shown once, on its saved row
    // with a Nearby chip, and connects as that row does: by easy connect where
    // it has it, never through the PIN prompt (James, 2026-12-17: "It should
    // just be in saved with a Unisim chip saying nearby and working with easy
    // connect"). It is that row when the address matches, or else the computer
    // name (its address may have changed since).
    fun savedMatch(h: NearbyHost): SavedConnection? =
        saved.firstOrNull { it.addr == h.addr }
            ?: saved.filter { it.hostname.isNotBlank() && it.hostname.equals(h.name, ignoreCase = true) }
                .maxByOrNull { it.lastConnected }
    val nearbyOnly = nearby.filter { savedMatch(it) == null }
    fun nearbyAddr(c: SavedConnection): String? = nearby.firstOrNull { savedMatch(it)?.addr == c.addr }?.addr
    val hasHidden = saved.any { it.hidden }

    Column(
        // Centre the content vertically so the camera + Scan button land mid-screen
        // (easy to reach with a thumb); it still scrolls if there are many hosts.
        modifier = Modifier.fillMaxSize().padding(24.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // The app icon above the primary action — tapping it also opens the scanner.
        Image(
            painter = painterResource(R.drawable.app_icon),
            contentDescription = "Scan to connect",
            modifier = Modifier
                .size(116.dp)
                .clip(RoundedCornerShape(26.dp))
                .clickable(onClick = startScan),
        )
        Text(
            "Universal Screens",
            style = MaterialTheme.typography.headlineMedium,
            fontWeight = FontWeight.Bold,
        )
        // What the app is for, and which device does what — a stranger who
        // installed it from the store otherwise sees "Scan to connect" with no
        // idea that the other half runs on their computer (2026-10-05).
        Text(
            "Use this phone as a clicker, trackpad, remote control or second screen for your computer.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = startScan,
            modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp),
            shape = RoundedCornerShape(50),
        ) {
            Icon(painterResource(R.drawable.sym_qr_code_scanner), contentDescription = null, modifier = Modifier.size(24.dp))
            Spacer(Modifier.width(10.dp))
            Text("Scan to connect", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
        }
        // First run only: once a computer is saved, they know the drill.
        if (saved.isEmpty()) {
            Text(
                "Open Universal Screens on your Windows PC, Mac or Linux computer and scan the code it shows. " +
                    "Not on your computer yet? It's free at opensource.unisim.co.uk/screens",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }

        if (nearbyOnly.isNotEmpty()) {
            SectionLabel("Nearby")
            nearbyOnly.forEach { h ->
                NearbyHostRow(host = h, onConnect = { nearbyPin = ""; nearbyTarget = h })
            }
        }

        if (visible.isNotEmpty()) {
            SectionLabel("Saved computers")
            visible.forEach { c ->
                val here = nearbyAddr(c)
                SavedConnectionRow(
                    conn = c,
                    nearby = here != null,
                    onConnect = {
                        // Nearby at a new address: move the row there first, so
                        // it stays one row (the pairing follows on connect, and
                        // the account gets the new address when it connects).
                        var addr = c.addr
                        if (here != null && here != c.addr) {
                            ConnectionStore.readdress(context, c.addr, here)
                            accountScope.launch { Account.forget(context, c.addr) }
                            addr = here
                            reload()
                        }
                        // Remembered mode → connect straight away; otherwise re-ask.
                        val m = runCatching { Mode.valueOf(c.mode) }.getOrNull()
                        if (m != null) onConnect(addr, m, c.pin) else onPrepare(addr, c.pin)
                    },
                    onRename = { renameDraft = c.customName; renaming = c },
                    onToggleHide = { ConnectionStore.setHidden(context, c.addr, !c.hidden); reload() },
                    onForget = if (c.addr in paired) ({ forgetting = c }) else null,
                    onDelete = {
                        // Delete forgets the pairing too: a removed row leaves
                        // no key behind that would let that computer back in
                        // with no PIN.
                        runCatching { ExtenderNative.nativeForgetHost(c.addr) }
                        ConnectionStore.delete(context, c.addr)
                        accountScope.launch { Account.forget(context, c.addr) }
                        reload()
                    },
                )
            }
        }
        if (hasHidden) {
            DisclosureLink(if (showHidden) "Hide hidden" else "Show hidden", open = showHidden, onClick = { showHidden = !showHidden })
        }

        // The two ways in that aren't a scan, folded away: most people just scan.
        // Beside it, Tune this app (TuneApp.kt) holds every setting.
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            DisclosureLink("Advanced", open = showAdvanced, onClick = { showAdvanced = !showAdvanced })
            Text("·", color = MaterialTheme.colorScheme.onSurfaceVariant)
            DisclosureLink("Tune this app", open = false, onClick = onOpenTune)
        }
        if (showAdvanced) {
            GroupedCard(Modifier.revealOnAppear()) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    SectionLabel("Connect by address")
                    FilledField(
                        value = addr,
                        onValueChange = { addr = it },
                        placeholder = "Computer (ip:port)",
                        leading = R.drawable.sym_lan,
                        keyboardType = KeyboardType.Uri,
                        trailing = {
                            IconButton(onClick = startScan) {
                                Icon(painterResource(R.drawable.sym_qr_code_scanner), contentDescription = "Scan the code", tint = BrandOrange)
                            }
                        },
                    )
                    FilledField(
                        value = pin,
                        onValueChange = { pin = it.filter { c -> c.isDigit() }.take(4) },
                        placeholder = "PIN (on the computer)",
                        leading = R.drawable.sym_password,
                        keyboardType = KeyboardType.Number,
                    )
                    Button(
                        onClick = { onPrepare(addr, pin.toIntOrNull() ?: 0) },
                        enabled = addr.isNotBlank(),
                        shape = RoundedCornerShape(50),
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                    ) { Text("Connect", fontWeight = FontWeight.SemiBold) }

                    RowDivider(indent = 0)

                    // Cast to a browser: this phone becomes the remote for a browser tab.
                    // Uncommon (people usually just scan the host's QR), so it lives here:
                    // an inline "Web code" box and the button beneath it (no popup).
                    SectionLabel("Cast to a browser screen", Modifier.padding(top = 4.dp))
                    FilledField(
                        value = castDraft,
                        onValueChange = { castDraft = it.uppercase().filter { c -> c.isLetterOrDigit() }.take(8) },
                        placeholder = "Web code",
                        leading = R.drawable.sym_cast,
                    )
                    OutlinedButton(
                        onClick = { if (castDraft.length in 4..8) onCast(castDraft) },
                        enabled = castDraft.length in 4..8,
                        shape = RoundedCornerShape(50),
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                    ) { Text("Cast to this screen") }
                    Text(
                        "Open …/screens/receive on the screen you want to drive, then enter the code it shows.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        joinStatus?.let { Text(it) }
        if (status.isNotEmpty()) Text(status)

        // "Forget this computer": confirm, then drop the pairing (and the PIN
        // saved with the row), so the next connection asks for the code. The
        // row itself stays; Delete is what removes it.
        forgetting?.let { target ->
            val words = Messages.forget(Knowledge.language(context))
            AlertDialog(
                onDismissRequest = { forgetting = null },
                title = { Text(words.title) },
                text = { Text(words.body) },
                confirmButton = {
                    TextButton(onClick = {
                        ExtenderNative.nativeForgetHost(target.addr)
                        ConnectionStore.clearPin(context, target.addr)
                        forgetting = null
                        reload()
                    }) { Text(words.confirm) }
                },
                dismissButton = {
                    TextButton(onClick = { forgetting = null }) { Text(words.cancel) }
                },
            )
        }

        // Rename dialog for a saved host.
        renaming?.let { target ->
            AlertDialog(
                onDismissRequest = { renaming = null },
                title = { Text("Rename host") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Give this saved host a friendly name. Leave blank to reset to its device name.")
                        OutlinedTextField(
                            value = renameDraft,
                            onValueChange = { renameDraft = it },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                },
                confirmButton = {
                    TextButton(onClick = {
                        ConnectionStore.setCustomName(context, target.addr, renameDraft)
                        accountScope.launch { Account.remember(context, target.addr) }
                        renaming = null
                        reload()
                    }) { Text("Save") }
                },
                dismissButton = {
                    TextButton(onClick = { renaming = null }) { Text("Cancel") }
                },
            )
        }

        // PIN prompt for a Nearby host (no QR in this flow, so the PIN — shown
        // on the host under "Or type it in", is typed instead).
        nearbyTarget?.let { target ->
            AlertDialog(
                onDismissRequest = { nearbyTarget = null },
                title = { Text("Connect to ${target.name}") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Enter the 4-digit PIN shown in Universal Screens on that computer.")
                        OutlinedTextField(
                            value = nearbyPin,
                            onValueChange = { nearbyPin = it.filter { c -> c.isDigit() }.take(4) },
                            label = { Text("PIN") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                },
                confirmButton = {
                    TextButton(
                        enabled = nearbyPin.length == 4,
                        onClick = {
                            val enteredPin = nearbyPin.toIntOrNull() ?: 0
                            nearbyTarget = null
                            onPrepare(target.addr, enteredPin)
                        },
                    ) { Text("Connect") }
                },
                dismissButton = {
                    TextButton(onClick = { nearbyTarget = null }) { Text("Cancel") }
                },
            )
        }
    }
}

/** "Nearby" on a saved row whose computer is on this network now: the suite's
 *  chip, the accent on its own light tint, as the mode chip. */
@Composable
private fun NearbyChip() {
    Row(
        modifier = Modifier
            .background(BrandOrange.copy(alpha = 0.12f), RoundedCornerShape(50))
            .padding(horizontal = 7.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Icon(painterResource(R.drawable.sym_lan), contentDescription = null, tint = BrandOrange, modifier = Modifier.size(12.dp))
        Text("Nearby", style = MaterialTheme.typography.labelSmall, fontWeight = FontWeight.SemiBold, color = BrandOrange)
    }
}

/** One Nearby host: same card look as a saved row, but discovery-fed — no
 *  overflow menu (nothing to rename/forget; it vanishes when the host stops). */
@Composable
private fun NearbyHostRow(host: NearbyHost, onConnect: () -> Unit) {
    GroupedCard {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onConnect)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            IconTile(emoji = "📡")
            Column(Modifier.weight(1f)) {
                Text(host.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium)
                Text(
                    host.addr,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Text(
                "Connect",
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.SemiBold,
                color = BrandOrange,
            )
        }
    }
}

/**
 * After the address + PIN are known (scan or manual), choose how to use the host.
 * Implemented modes connect on tap; the rest are shown greyed as "coming soon".
 */
@Composable
fun ModePickerScreen(addr: String, onPick: (Mode, Boolean) -> Unit, onBack: () -> Unit) {
    var rememberChoice by remember { mutableStateOf(false) }
    var showMore by remember { mutableStateOf(false) }
    // The system Back button is the on-screen "Back": one step, no question.
    BackHandler(onBack = onBack)
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            "How do you want to use it?",
            style = MaterialTheme.typography.headlineSmall,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center,
        )
        Text(addr, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(6.dp))

        // Most-likely modes for a phone first; extend/Second screen is unlikely on
        // a phone, so it (and any other unlikely mode) tucks into "More options".
        listOf(Mode.CLICKER, Mode.TRACKPAD, Mode.VIEWER, Mode.FULL_CONTROL).forEach { m ->
            ModeOption(m) { onPick(m, rememberChoice) }
        }

        DisclosureLink("More options", open = showMore, onClick = { showMore = !showMore })
        if (showMore) {
            Column(Modifier.revealOnAppear(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                listOf(Mode.SECOND_SCREEN).forEach { m ->
                    ModeOption(m) { onPick(m, rememberChoice) }
                }
            }
        }

        // The iPhone's toggle row: the words on the left, the switch on the right.
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .clickable { rememberChoice = !rememberChoice }
                .padding(horizontal = 4.dp, vertical = 6.dp),
        ) {
            Text("Remember next time?", style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
            Switch(checked = rememberChoice, onCheckedChange = { rememberChoice = it })
        }

        TextButton(onClick = onBack) { Text("Back") }
    }
}

/** One selectable mode: a white card with the mode's orange symbol in its tinted
 *  tile, title and subtitle, and a faint chevron: the iOS `ModeOption`. */
@Composable
private fun ModeOption(mode: Mode, onClick: () -> Unit) {
    GroupedCard {
        Row(
            modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            IconTile(icon = mode.icon())
            Column(modifier = Modifier.weight(1f)) {
                Text(mode.label(), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                Text(
                    mode.subtitle(),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            RowChevron()
        }
    }
}

/** One saved host: a card — tap to quick-connect (in its remembered mode); an
 *  overflow menu holds Rename / Hide / Delete (mirrors the iOS ellipsis menu),
 *  plus "Forget this computer" when [onForget] is given (a paired host). */
@Composable
private fun SavedConnectionRow(
    conn: SavedConnection,
    nearby: Boolean = false,
    onConnect: () -> Unit,
    onRename: () -> Unit,
    onToggleHide: () -> Unit,
    onDelete: () -> Unit,
    onForget: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    var menuOpen by remember { mutableStateOf(false) }
    GroupedCard {
        Row(
            modifier = Modifier.padding(start = 4.dp, end = 2.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(onClick = onConnect)
                    .padding(8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                IconTile(emoji = deviceEmoji(conn.os))
                Column {
                    // Top line: the device name — the user's friendly name if set,
                    // else the host's machine name, else a friendly OS fallback
                    // (e.g. "Windows device"). Never the IP (that goes below).
                    val title = when {
                        conn.customName.isNotBlank() -> conn.customName
                        conn.hostname.isNotBlank() -> conn.hostname
                        else -> deviceFallback(conn.os)
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium)
                        if (nearby) NearbyChip()
                    }
                    // Second line: the address (details), plus the remembered mode if
                    // there is one (tapping re-asks for the mode when there isn't).
                    val sub = if (conn.mode.isBlank()) conn.addr else "${conn.addr}  ·  ${modeLabel(conn.mode)}"
                    Text(sub, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Box {
                // The glyph says nothing to a screen reader, so the button carries
                // the spoken name and the glyph itself is kept out of it.
                val moreLabel = Messages.moreOptions(Knowledge.language(context))
                IconButton(
                    onClick = { menuOpen = true },
                    modifier = Modifier.semantics { contentDescription = moreLabel },
                ) {
                    Text(
                        "⋯",
                        fontSize = 22.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.clearAndSetSemantics {},
                    )
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(text = { Text("Rename") }, onClick = { menuOpen = false; onRename() })
                    DropdownMenuItem(
                        text = { Text(if (conn.hidden) "Unhide" else "Hide") },
                        onClick = { menuOpen = false; onToggleHide() },
                    )
                    if (onForget != null) {
                        DropdownMenuItem(
                            text = { Text(Messages.forget(Knowledge.language(context)).menu) },
                            onClick = { menuOpen = false; onForget() },
                        )
                    }
                    DropdownMenuItem(text = { Text("Delete") }, onClick = { menuOpen = false; onDelete() })
                }
            }
        }
    }
}

/**
 * Presentation remote: each button taps a key on the host. A control-only host
 * (the Windows clicker host) also pushes a still JPEG preview of the current
 * slide after each tap, shown at the top.
 */
@Composable
fun ClickerScreen(session: ExtenderSession, addr: String) {
    val context = LocalContext.current
    var preview by remember { mutableStateOf<ImageBitmap?>(null) }
    var nextPreview by remember { mutableStateOf<ImageBitmap?>(null) }
    var prevPreview by remember { mutableStateOf<ImageBitmap?>(null) }
    var scanned by remember { mutableStateOf(false) }
    var windowList by remember { mutableStateOf<List<Pair<Long, String>>>(emptyList()) }
    var windowMenuOpen by remember { mutableStateOf(false) }
    var showMore by remember { mutableStateOf(false) }
    var startShowOnFocus by remember { mutableStateOf(true) }
    // When locked, every control on this screen is disabled so a stray touch can't
    // fire a key; only the central lock toggle stays live so it can be unlocked.
    var locked by remember { mutableStateOf(false) }
    DisposableEffect(session) {
        session.startPump(object : ExtenderSession.FrameSink {
            override fun onStart(width: Int, height: Int, codec: Int, csd: ByteArray) {}
            override fun onFrame(data: ByteArray, keyframe: Boolean, ptsValue: Long) {}
            override fun onSnapshot(width: Int, height: Int, slot: Int, jpeg: ByteArray) {
                // Empty jpeg for an adjacent slot means "no slide there" -> clear it.
                val bmp = if (jpeg.isEmpty()) null else BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size)
                runOnUi {
                    when {
                        slot < 0 -> prevPreview = bmp?.asImageBitmap()
                        slot > 0 -> nextPreview = bmp?.asImageBitmap()
                        bmp != null -> preview = bmp.asImageBitmap()
                    }
                }
            }
            override fun onHostInfo(os: String, name: String) {
                ConnectionStore.setIdentity(context, addr, os, name)
            }
            override fun onWindowList(windows: List<Pair<Long, String>>) {
                runOnUi { windowList = windows }
            }
            override fun onEnded() {}
        })
        onDispose { }
    }
    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Always reserve the 16:9 slot so the layout doesn't jump when the first
        // preview arrives; show a spinner placeholder until then.
        Box(
            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f),
            contentAlignment = Alignment.Center,
        ) {
            val slide = preview
            if (slide != null) {
                Image(
                    bitmap = slide,
                    contentDescription = "Current slide",
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    CircularProgressIndicator()
                    Spacer(Modifier.height(8.dp))
                    Text("Waiting for slide preview…", style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        // Build (or rebuild) the look-ahead cache, and pick which host window gets
        // the keystrokes (in case the document lost focus).
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Button(onClick = { session.scanDeck(); scanned = true }, enabled = !locked) {
                Text(if (scanned) "Rescan deck" else "Scan deck")
            }
            Box {
                Button(onClick = { session.listWindows(); windowMenuOpen = true }, enabled = !locked) {
                    Text("Focus window ▾")
                }
                DropdownMenu(expanded = windowMenuOpen, onDismissRequest = { windowMenuOpen = false }) {
                    if (windowList.isEmpty()) {
                        DropdownMenuItem(text = { Text("No windows") }, onClick = { windowMenuOpen = false })
                    } else {
                        windowList.forEach { (id, title) ->
                            DropdownMenuItem(
                                text = { Text(title, maxLines = 1) },
                                onClick = { session.focusWindow(id, startShowOnFocus); windowMenuOpen = false },
                            )
                        }
                    }
                }
            }
        }
        // When set, focusing a window also starts its slideshow (F5). Turn off for
        // PDFs in a browser, where F5 reloads the page.
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Switch(checked = startShowOnFocus, onCheckedChange = { startShowOnFocus = it }, enabled = !locked)
            Text("Start show on focus (F5)", style = MaterialTheme.typography.bodySmall)
        }
        if (!scanned) {
            Text(
                "Tap Scan deck to preview the previous/next slides (keep the document focused).",
                style = MaterialTheme.typography.bodySmall,
            )
        }
        // Prev / Next, each with its slide preview above it. The previous slide is
        // dimmed so the focus stays on what's coming next.
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.Bottom,
        ) {
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                PreviewTile(prevPreview, dim = true, label = "Previous slide")
                BigButton("◀  Prev", enabled = !locked) { session.tapKey(HidKeys.PAGE_UP) }
            }
            // The lock sits in the middle of the two nav buttons — a direct tap
            // toggles it; a tap-and-swipe is ignored.
            LockToggle(locked = locked) { locked = !locked }
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                PreviewTile(nextPreview, dim = false, label = "Next slide")
                BigButton("Next  ▶", enabled = !locked) { session.tapKey(HidKeys.PAGE_DOWN) }
            }
        }
        TalkTimerRow(enabled = !locked)
        // Keep the remote uncluttered: the secondary actions hide behind a toggle.
        TextButton(onClick = { showMore = !showMore }, enabled = !locked) {
            Text(if (showMore) "Fewer options" else "More options")
        }
        if (showMore) {
            Column(Modifier.revealOnAppear(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                    Button(onClick = { session.tapKey(HidKeys.HOME) }, enabled = !locked) { Text("First") }
                    Button(onClick = { session.tapKey(HidKeys.END) }, enabled = !locked) { Text("Last") }
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                    // No universal "blank" key: PowerPoint uses B (black), Keynote / Google
                    // Slides use '.' — so expose both (see docs/M6-presentation-clicker.md).
                    Button(onClick = { session.tapKey(HidKeys.B) }, enabled = !locked) { Text("Blank (PPT)") }
                    Button(onClick = { session.tapKey(HidKeys.PERIOD) }, enabled = !locked) { Text("Blank (.)") }
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                    Button(onClick = { session.tapKey(HidKeys.F5) }, enabled = !locked) { Text("Start (F5)") }
                    Button(onClick = { session.tapKey(HidKeys.ESCAPE) }, enabled = !locked) { Text("End (Esc)") }
                }
            }
        }
    }
}

@Composable
private fun BigButton(label: String, enabled: Boolean = true, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        enabled = enabled,
        // As wide as its side of the row, or a small phone squashed Next.
        modifier = Modifier.widthIn(max = 150.dp).fillMaxWidth().height(90.dp),
        contentPadding = PaddingValues(horizontal = 8.dp),
    ) {
        Text(label, style = MaterialTheme.typography.titleLarge, maxLines = 1)
    }
}

/**
 * A lock toggle that guards a screen against accidental presses. Locked → a closed
 * padlock on a yellow background; unlocked → just an open padlock on a transparent
 * background. It reacts only to a clean, direct tap: a tap that turns into a swipe
 * (or any drag passing over it) is ignored, and the touch is consumed so it never
 * leaks through to a gesture surface underneath (e.g. the trackpad).
 */
@Composable
private fun LockToggle(locked: Boolean, onToggle: () -> Unit) {
    val tapSlop = 16f
    Box(
        modifier = Modifier
            .size(64.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (locked) Color(0xFFFFD600) else Color.Transparent)
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    var moved = 0f
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.firstOrNull { it.id == down.id }
                        if (change != null) {
                            moved += (change.position - change.previousPosition).getDistance()
                            change.consume()
                        }
                        if (event.changes.none { it.pressed }) break
                    }
                    if (moved < tapSlop) onToggle()
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        Text(if (locked) "🔒" else "🔓", fontSize = 30.sp)
    }
}

/** A 150dp-wide slide thumbnail above a nav button. When there's no slide (the
 *  ends of the deck, or before a scan) it shows the Universal Screens icon as a
 *  placeholder. [dim] fades the previous-slide preview so the next one stands out. */
@Composable
private fun PreviewTile(bitmap: ImageBitmap?, dim: Boolean, label: String) {
    val mod = Modifier.widthIn(max = 150.dp).fillMaxWidth().aspectRatio(16f / 9f)
    if (bitmap != null) {
        Image(
            bitmap = bitmap,
            contentDescription = label,
            contentScale = ContentScale.Fit,
            alpha = if (dim) 0.4f else 1f,
            modifier = mod,
        )
    } else {
        Box(mod, contentAlignment = Alignment.Center) {
            Image(
                painter = painterResource(R.drawable.app_icon),
                contentDescription = "Universal Screens",
                modifier = Modifier.size(40.dp),
                alpha = 0.3f,
            )
        }
    }
}

/**
 * Streams the host's screen via MediaCodec into a TextureView, letterboxed to the
 * host's aspect ratio. In Mirror, pinch zooms, a drag pans (when zoomed) and a tap
 * toggles the top bar. In Remote control ([forwardInput]) the screen becomes a
 * trackpad laid over the picture, with Left/Right buttons along the bottom — see
 * [RemoteControlLayer].
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StreamScreen(
    session: ExtenderSession,
    addr: String,
    forwardInput: Boolean,
    onToggleChrome: () -> Unit,
) {
    val context = LocalContext.current
    // The host's screen aspect ratio (width/height), learned from StreamStart, so
    // we can letterbox instead of stretching.
    var videoAspect by remember { mutableStateOf<Float?>(null) }
    // The stream's size in pixels, also from StreamStart: Remote control turns a
    // finger's travel across the picture into that many host pixels.
    var videoSize by remember { mutableStateOf(IntSize.Zero) }
    // The picture's on-screen size before zoom, and the whole area it sits in.
    var viewSize by remember { mutableStateOf(IntSize.Zero) }
    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    // Zoom/pan. Mirror's own gesture drives it; in Remote control the layer does.
    var scale by remember { mutableStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val moves = rememberCoroutineScope()
    // Remote control: the zoom and pan last chosen by hand, and the area they were
    // chosen in. As the keyboard takes space and gives it back, the picture is
    // placed from this, so it goes back to exactly where it was.
    var chosen by remember { mutableStateOf(RemotePlacement()) }
    val density = LocalDensity.current
    // The status bar and the bar under it.
    val headroom = WindowInsets.statusBars.getTop(density) + with(density) { 56.dp.toPx() }
    val ime = WindowInsets.ime
    val typing = forwardInput && ime.getBottom(density) > 0
    // What is on screen: [chosen], or moved from it to show the field being typed
    // into, and the way between the two.
    var move by remember { mutableStateOf(RemoteMove(RemotePlacement(), RemotePlacement())) }
    val zoom = if (forwardInput) move.scale else scale
    // Worked out as the picture is placed, not in an effect: an effect lands a
    // frame late, and the picture hopped each time the keyboard opened.
    val shift: () -> Offset = {
        val aspect = videoAspect
        if (forwardInput && aspect != null && chosen.area != IntSize.Zero) {
            move.offsetIn(containerSize, aspect, typing)
        } else offset
    }
    // Keep the field in sight over the keyboard, as the iPhone does (James,
    // 2026-12-23). Starts with the keyboard and aims for where it will stop, so
    // the picture makes one move, and goes back to [chosen] as it closes.
    val (field, setField) = remember { mutableStateOf<Rect?>(null) }
    // The keyboard came up on an unzoomed picture: zoom to the field, once.
    var zoomToField by remember { mutableStateOf(false) }
    val navBottom = WindowInsets.navigationBars.getBottom(density)
    val imeGoal = if (forwardInput) WindowInsets.imeAnimationTarget.getBottom(density) else 0
    LaunchedEffect(imeGoal > 0) { zoomToField = imeGoal > 0 && move.scale <= 1.01f }
    LaunchedEffect(imeGoal, field, videoAspect, zoomToField) {
        val aspect = videoAspect
        if (!forwardInput || aspect == null || chosen.area == IntSize.Zero) return@LaunchedEffect
        val now = RemotePlacement(containerSize, move.scale, shift(), headroom)
        val to = if (imeGoal <= 0) {
            chosen
        } else {
            val f = field ?: return@LaunchedEffect
            val imeNow = ime.getBottom(density)
            val keys = if (imeNow > 0) 0 else with(density) { REMOTE_KEYS_SPACE.roundToPx() }
            val area = IntSize(
                containerSize.width,
                maxOf(1, containerSize.height + maxOf(imeNow, navBottom) - maxOf(imeGoal, navBottom) - keys),
            )
            // From where the picture is heading, not where it has got to.
            val here = RemotePlacement(area, move.to.scale, move.to.offsetIn(area, aspect, true), headroom)
            with(density) {
                here.showing(f, aspect, zoomToField, 24.dp.toPx(), 22.dp.toPx())
            }.also { if (it == here) return@LaunchedEffect }
        }
        if (to == move.to) return@LaunchedEffect
        val next = RemoteMove(now, to)
        move = next
        // Not in this effect: a change of field mid-move would stop it half way.
        moves.launch { next.progress.animateTo(1f, tween(250)) }
    }
    // Counts the host's requests for the keyboard: a tap clicked into a text
    // field on the computer (James, 2026-12-20, as on the iPhone).
    var keyboardAsks by remember { mutableStateOf(0) }
    // The computer's system, for the key row's names: what it was last time, then
    // what it says on connecting.
    var hostOs by remember {
        mutableStateOf(ConnectionStore.load(context).find { it.addr == addr }?.os.orEmpty())
    }
    // The host puts its pointer where a tap is (protocol v13): a tap clicks
    // there rather than at wherever the trackpad left the pointer (James,
    // 2026-12-21: every tap on a text field, "before realising I have to use
    // it like a trackpad").
    var pointerFollows by remember { mutableStateOf(false) }
    // Where the picture's area sits on screen, to turn a tap into a point on it.
    var containerOrigin by remember { mutableStateOf(Offset.Zero) }

    // Size the video area to the host's aspect ratio (centred → letterboxed) once known.
    var viewModifier =
        (if (videoAspect != null) Modifier.aspectRatio(videoAspect!!) else Modifier.fillMaxSize())
            .onSizeChanged { viewSize = it }
            .graphicsLayer {
                val z = if (forwardInput) move.scale else scale
                scaleX = z
                scaleY = z
                val o = shift()
                translationX = o.x
                translationY = o.y
                clip = true
            }
    if (!forwardInput) {
        // Mirror: pinch to zoom, drag to pan (when zoomed), tap toggles the bar.
        viewModifier = viewModifier
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown()
                    var moved = false
                    while (true) {
                        val event = awaitPointerEvent()
                        val zoom = event.calculateZoom()
                        val pan = event.calculatePan()
                        if (zoom != 1f || pan != Offset.Zero) {
                            moved = true
                            scale = (scale * zoom).coerceIn(1f, 5f)
                            offset = if (scale > 1f) {
                                val maxX = size.width * (scale - 1f) / 2f
                                val maxY = size.height * (scale - 1f) / 2f
                                Offset(
                                    (offset.x + pan.x).coerceIn(-maxX, maxX),
                                    (offset.y + pan.y).coerceIn(-maxY, maxY),
                                )
                            } else {
                                Offset.Zero
                            }
                            event.changes.forEach { it.consume() }
                        }
                        if (event.changes.none { it.pressed }) break
                    }
                    if (!moved) onToggleChrome() // a clean tap toggles the bar
                }
            }
    }

    Box(modifier = Modifier.fillMaxSize().background(Color.Black)) {
        // Remote control lays the picture out ABOVE the bottom buttons (and the
        // keyboard when it is up), so no part of the computer's screen sits under
        // them, zoomed or not (James, 2026-12-19: "Always show the screen above the
        // bottom bar so you can still interact with it, even when zoomed in"). The
        // area is clipped, so a zoomed picture never draws under the bar either.
        // REMOTE_BAR_SPACE = the 56 dp buttons and their 8 dp above and below.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .then(
                    if (forwardInput) {
                        Modifier.navigationBarsPadding().imePadding().padding(
                            // The key row sits above the buttons while typing.
                            bottom = REMOTE_BAR_SPACE +
                                if (typing) REMOTE_KEYS_SPACE else 0.dp,
                        )
                    } else Modifier,
                )
                .clipToBounds()
                .onSizeChanged {
                    containerSize = it
                    if (chosen.area == IntSize.Zero) {
                        chosen = chosen.copy(area = it, headroom = headroom)
                        move = RemoteMove(chosen, chosen)
                    }
                }
                .onGloballyPositioned { containerOrigin = it.positionInRoot() },
            contentAlignment = Alignment.Center,
        ) {
            AndroidView(modifier = viewModifier, factory = { ctx ->
                TextureView(ctx).apply {
                    surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                        private var decoder: VideoDecoder? = null

                        override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) {
                            val surface = Surface(st)
                            session.startPump(object : ExtenderSession.FrameSink {
                                override fun onStart(width: Int, height: Int, codec: Int, csd: ByteArray) {
                                    if (width > 0 && height > 0) {
                                        runOnUi {
                                            videoAspect = width.toFloat() / height.toFloat()
                                            videoSize = IntSize(width, height)
                                        }
                                    }
                                    decoder = VideoDecoder(width, height, codec, csd, surface)
                                }

                                override fun onFrame(data: ByteArray, keyframe: Boolean, ptsValue: Long) {
                                    // Host streams at ~20 fps; approximate a microsecond PTS.
                                    decoder?.decode(data, ptsValue * 16_666)
                                }

                                override fun onHostInfo(os: String, name: String) {
                                    ConnectionStore.setIdentity(context, addr, os, name)
                                    runOnUi { hostOs = os }
                                }

                                override fun onFocus(field: Rect?) {
                                    runOnUi { setField(field) }
                                }

                                override fun onOpenKeyboard() {
                                    runOnUi { keyboardAsks++ }
                                }

                                override fun onPointerFollowsTaps() {
                                    runOnUi { pointerFollows = true }
                                }

                                override fun onEnded() {
                                    decoder?.release()
                                    decoder = null
                                }
                            })
                        }

                        override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {}
                        override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                            decoder?.release()
                            decoder = null
                            return true
                        }

                        override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
                    }
                }
            })
        }

        if (forwardInput) {
            RemoteControlLayer(
                session = session,
                videoSize = videoSize,
                viewSize = viewSize,
                containerSize = containerSize,
                scale = zoom,
                headroom = headroom,
                onTransform = { s, o ->
                    chosen = RemotePlacement(containerSize, s, o, headroom)
                    move = RemoteMove(chosen, chosen)
                    zoomToField = false
                },
                currentOffset = shift,
                onToggleChrome = onToggleChrome,
                keyboardAsks = keyboardAsks,
                hostOs = hostOs,
                pointerFollows = pointerFollows,
                containerOrigin = { containerOrigin },
            )
        }
    }
}

/** The bottom of the screen Remote control keeps for its buttons (see StreamScreen). */
private val REMOTE_BAR_SPACE = 72.dp

/**
 * And for the key row over them while typing: its 44 dp keys. The picture meets
 * them with no gap (James, 2026-12-23), so the 8 dp above the bar is not added twice.
 */
private val REMOTE_KEYS_SPACE = 44.dp

/** Which way a two-finger Remote control gesture went — decided early, then kept. */
private enum class TwoFinger { UNDECIDED, VIEW, SCROLL }

/**
 * Remote control over the streamed picture. Nothing a finger does here clicks
 * unless it is meant to:
 *
 *  • **one finger** moves the pointer — relative, like a trackpad laid over the
 *    picture, scaled so the pointer crosses as much of the host's screen as the
 *    finger crosses of the picture (so it gets finer as you zoom in);
 *  • a **quick tap** left-clicks (skipped while Left is held): where the finger
 *    is, when the host puts its pointer where it's told ([pointerFollows],
 *    protocol v13), else where the pointer already is; a quick **two-finger
 *    tap** right-clicks;
 *  • **two fingers** pinch to zoom and drag to pan the picture on the phone only
 *    — or, at 1×, drag to scroll the host. Nothing is clicked while zooming or
 *    panning;
 *  • **Left / Right** buttons click at the pointer; double-tap Left to hold it
 *    down (to select text or drag), tap it again to let go.
 *
 * Otherwise it is relative motion, buttons and scroll, which every host
 * injects. Matches the iPhone's `RemoteSurfaceView`.
 */
@Composable
private fun RemoteControlLayer(
    session: ExtenderSession,
    videoSize: IntSize,
    viewSize: IntSize,
    containerSize: IntSize,
    scale: Float,
    headroom: Float,
    onTransform: (Float, Offset) -> Unit,
    currentOffset: () -> Offset,
    onToggleChrome: () -> Unit,
    keyboardAsks: Int,
    hostOs: String,
    pointerFollows: Boolean,
    containerOrigin: () -> Offset,
) {
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    // The gesture loop outlives recompositions, so it reads these through
    // updated-state holders rather than the values it first saw.
    val video by rememberUpdatedState(videoSize)
    val picture by rememberUpdatedState(viewSize)
    val container by rememberUpdatedState(containerSize)
    val zoom by rememberUpdatedState(scale)
    val follows by rememberUpdatedState(pointerFollows)
    // This layer's own place on screen: a touch here is measured from it.
    var layerOrigin by remember { mutableStateOf(Offset.Zero) }
    var leftHeld by remember { mutableStateOf(false) }
    var pendingLeft by remember { mutableStateOf<Job?>(null) }
    // The phone's keyboard, typing on the computer (RemoteKeyboard.kt). Whether
    // it is up is read from the insets, so Back or the keyboard's own hide key
    // leave the button showing the right state.
    var keyCatcher by remember { mutableStateOf<KeyCatcherView?>(null) }
    val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    // Cmd, Shift and the rest, tapped in the key row and waiting for their key.
    val modifiers = remember { RemoteModifiers() }
    LaunchedEffect(typing) { modifiers.clear() }
    // Several lines copied on this phone, waiting for how to type them.
    var pasting by remember { mutableStateOf<PastedText?>(null) }
    pasting?.let { text ->
        PasteQuestion(
            text,
            onType = { enter ->
                pasting = null
                text.typeOn(session, enter)
            },
            onDismiss = { pasting = null },
        )
    }
    val keysUp by rememberUpdatedState(typing)
    val topBar by rememberUpdatedState(headroom)
    // A tap clicked into a text field on the computer: bring the keyboard up,
    // as tapping a field on the phone itself does.
    LaunchedEffect(keyboardAsks) {
        if (keyboardAsks > 0 && !typing) keyCatcher?.show()
    }
    var showHint by remember { mutableStateOf(true) }
    val tapSlop = 16f
    val tapMaxMs = 300L
    val doubleTapMs = 300L
    val zoomThreshold = 0.06f
    val travelThreshold = 24f
    val scrollDivisor = 40f

    fun click(button: Int) {
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        session.sendMouseButton(button, true)
        session.sendMouseButton(button, false)
    }
    fun setLeftHeld(on: Boolean) {
        if (on == leftHeld) return
        view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        session.sendMouseButton(0, on)
        leftHeld = on
    }
    // One tap on Left clicks — held back a moment in case a second tap follows,
    // because click-then-press would reach the host as a double-click (which
    // maximises a window you meant to drag). A second tap in time holds the button
    // instead, and a tap while it's held lets go.
    fun onLeftTap() {
        val pending = pendingLeft
        when {
            leftHeld -> setLeftHeld(false)
            pending?.isActive == true -> {
                pending.cancel()
                pendingLeft = null
                setLeftHeld(true)
            }
            else -> pendingLeft = scope.launch {
                delay(doubleTapMs)
                pendingLeft = null
                click(0)
            }
        }
    }
    // Zoom by [by] about [focus] (so the point under the fingers stays put), pan by
    // [pan], and keep the picture covering the screen along any axis where it
    // overflows it. Returns the new scale and offset.
    fun zoomPan(s0: Float, o0: Offset, by: Float, pan: Offset, focus: Offset): Pair<Float, Offset> {
        val s1 = (s0 * by).coerceIn(1f, 5f)
        val f = focus - Offset(container.width / 2f, container.height / 2f)
        val o = f - (f - o0) * (s1 / s0) + pan
        return s1 to RemotePlacement.clamp(o, s1, Size(picture.width.toFloat(), picture.height.toFloat()), container, keysUp, topBar)
    }

    // Where a touch at [at] (in this layer) falls on the streamed picture, 0..1
    // each way, or null off the picture (its black bars). The picture sits in
    // the middle of its area, scaled by [s] about its centre and moved by [o].
    fun onPicture(at: Offset, s: Float, o: Offset): Offset? {
        if (picture.width <= 0 || picture.height <= 0) return null
        val p = at + layerOrigin - containerOrigin()
        val cx = container.width / 2f + o.x
        val cy = container.height / 2f + o.y
        val u = (p.x - cx) / (picture.width * s) + 0.5f
        val v = (p.y - cy) / (picture.height * s) + 0.5f
        return if (u in 0f..1f && v in 0f..1f) Offset(u, v) else null
    }

    LaunchedEffect(Unit) {
        delay(6_000)
        showHint = false
    }
    // The layout makes its own room for the keyboard (imePadding). Left to itself
    // Android also moves the whole window, down by the status bar's height, and
    // the keyboard then covered half of Left / Right (Phone 2, 2026-12-23).
    DisposableEffect(view) {
        val window = (view.context as? Activity)?.window
        val before = window?.attributes?.softInputMode
        @Suppress("DEPRECATION")
        window?.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        onDispose { if (before != null) window.setSoftInputMode(before) }
    }
    // Safety net: never leave the left button stuck down on the host.
    DisposableEffect(Unit) {
        onDispose { if (leftHeld) session.sendMouseButton(0, false) }
    }

    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .onGloballyPositioned { layerOrigin = it.positionInRoot() }
                .pointerInput(session) {
                    // Sub-pixel remainders, so slow or zoomed-in motion isn't rounded
                    // away (the Windows and Linux hosts inject whole pixels).
                    var carryX = 0f
                    var carryY = 0f
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        // Gesture-local zoom/pan: pushed out on every step, but read
                        // back from here, as state only catches up on recomposition.
                        var s = zoom
                        var o = currentOffset()
                        var maxPointers = 1
                        var moved = 0f
                        var mode = TwoFinger.UNDECIDED
                        var zoomSoFar = 1f
                        var travel = 0f
                        var lastUptime = down.uptimeMillis
                        while (true) {
                            val event = awaitPointerEvent()
                            val pressed = event.changes.count { it.pressed }
                            maxPointers = maxOf(maxPointers, pressed)
                            lastUptime = event.changes.maxOf { it.uptimeMillis }
                            if (maxPointers >= 2) {
                                // Once a second finger has landed, the gesture is about
                                // the picture (or scrolling) until every finger lifts —
                                // never pointer motion.
                                if (pressed >= 2) {
                                    val by = event.calculateZoom()
                                    val pan = event.calculatePan()
                                    zoomSoFar *= by
                                    travel += pan.getDistance()
                                    moved += abs(pan.x) + abs(pan.y)
                                    if (mode == TwoFinger.UNDECIDED) {
                                        mode = when {
                                            abs(zoomSoFar - 1f) > zoomThreshold -> TwoFinger.VIEW
                                            travel > travelThreshold ->
                                                if (s > 1f) TwoFinger.VIEW else TwoFinger.SCROLL
                                            else -> TwoFinger.UNDECIDED
                                        }
                                    }
                                    when (mode) {
                                        TwoFinger.VIEW -> {
                                            val next = zoomPan(s, o, by, pan, event.calculateCentroid(useCurrent = true))
                                            s = next.first
                                            o = next.second
                                            onTransform(s, o)
                                        }
                                        // Natural direction, like the Trackpad mode.
                                        TwoFinger.SCROLL ->
                                            session.sendScroll(pan.x / scrollDivisor, -pan.y / scrollDivisor)
                                        TwoFinger.UNDECIDED -> {}
                                    }
                                }
                            } else {
                                val change = event.changes.first()
                                val d = change.position - change.previousPosition
                                moved += abs(d.x) + abs(d.y)
                                if (change.pressed && d != Offset.Zero) {
                                    // Host pixels per screen pixel at the current zoom.
                                    val shown = picture.width * s
                                    val k = if (video.width > 0 && shown > 0f) video.width / shown else 1f
                                    carryX += d.x * k
                                    carryY += d.y * k
                                    val ix = carryX.toInt()
                                    val iy = carryY.toInt()
                                    if (ix != 0 || iy != 0) {
                                        carryX -= ix
                                        carryY -= iy
                                        session.sendMouseMoveRelative(ix.toFloat(), iy.toFloat())
                                    }
                                }
                            }
                            event.changes.forEach { it.consume() }
                            if (event.changes.none { it.pressed }) break
                        }
                        // A quick, near-stationary touch that never became a zoom, pan
                        // or scroll is a click: two fingers = right. Left is skipped
                        // while it's held down.
                        val quick = lastUptime - down.uptimeMillis < tapMaxMs
                        if (quick && moved < tapSlop && mode == TwoFinger.UNDECIDED) {
                            if (maxPointers >= 2) {
                                click(1)
                            } else if (!leftHeld) {
                                // Click where the finger is, when the host can put
                                // its pointer there; a tap on the black bars
                                // clicks nothing.
                                val at = if (follows) onPicture(down.position, s, o) else null
                                when {
                                    at != null -> {
                                        session.sendMouseMove(at.x, at.y)
                                        click(0)
                                    }
                                    !follows -> click(0)
                                }
                            }
                        }
                    }
                },
        )

        // Touches become pointer input, so the bar can't be toggled by tapping the
        // picture. This dim, always-present handle does it: press and hold to
        // show/hide the bar. Its own touches are consumed (no stray host click).
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(12.dp)
                .size(48.dp)
                .pointerInput(Unit) { detectTapGestures(onLongPress = { onToggleChrome() }) },
            contentAlignment = Alignment.Center,
        ) {
            Image(
                painter = painterResource(R.drawable.app_icon),
                contentDescription = "Press and hold to show or hide the controls",
                modifier = Modifier.size(44.dp),
                alpha = 0.4f,
            )
        }

        // Takes the phone keyboard's input; 1 dp and see-through, never touched.
        AndroidView(
            factory = { ctx -> KeyCatcherView(ctx).also { keyCatcher = it } },
            update = {
                it.session = session
                it.modifiers = modifiers
            },
            modifier = Modifier.size(1.dp).alpha(0.01f),
        )

        // Left / Right, plus a zoom chip while zoomed. The column has no pointer
        // input of its own, so touches in its gaps still reach the surface.
        // It rides above the keyboard while typing.
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .navigationBarsPadding()
                .imePadding()
                .padding(8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            if (scale > 1.01f) {
                // At the far left, out of the picture's way; a tap goes back to
                // 1× (James, 2026-12-23).
                Box(
                    modifier = Modifier
                        .align(Alignment.Start)
                        .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClickLabel = "Reset zoom",
                        ) {
                            onTransform(
                                1f,
                                RemotePlacement.clamp(
                                    Offset.Zero, 1f,
                                    Size(picture.width.toFloat(), picture.height.toFloat()), container, typing, headroom,
                                ),
                            )
                        },
                    contentAlignment = Alignment.BottomStart,
                ) {
                    Text(
                        "${"%.1f".format(scale).removeSuffix(".0").removeSuffix(",0")}×",
                        color = Color.White,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .clip(RoundedCornerShape(50))
                            .background(Color.Black.copy(alpha = 0.6f))
                            .padding(horizontal = 12.dp, vertical = 6.dp),
                    )
                }
                Spacer(Modifier.height(8.dp))
            }
            if (showHint && !leftHeld && !typing) {
                Text(
                    if (pointerFollows) "Tap to click there · drag to move the pointer · two fingers to zoom or scroll"
                    else "Drag to move · tap to click · two fingers to zoom or scroll",
                    color = Color.White.copy(alpha = 0.8f),
                    fontSize = 11.sp,
                    modifier = Modifier
                        .clip(RoundedCornerShape(50))
                        .background(Color.Black.copy(alpha = 0.45f))
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                )
                Spacer(Modifier.height(8.dp))
            }
            if (typing) {
                RemoteKeyRow(session, modifiers, hostOs, onPaste = {
                    modifiers.clear()
                    val text = PastedText.fromClipboard(view.context)
                    when {
                        text == null -> Toast.makeText(view.context, "No text copied on this phone", Toast.LENGTH_SHORT).show()
                        text.tooLong || text.lines.size > 1 -> pasting = text
                        else -> text.typeOn(session, enter = true)
                    }
                })
                Spacer(Modifier.height(8.dp))
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FindPointerButton {
                    view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                    scope.launch { shakePointer(session) }
                }
                MouseButton(
                    label = if (leftHeld) "Left held" else "Left",
                    hint = if (leftHeld) "Tap to let go" else "Double-tap to hold",
                    active = leftHeld,
                    modifier = Modifier.weight(1f),
                    onTap = { onLeftTap() },
                )
                MouseButton(label = "Right", hint = null, active = false, modifier = Modifier.weight(1f)) { click(1) }
                KeyboardButton(typing = typing) {
                    view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                    if (typing) keyCatcher?.hide() else keyCatcher?.show()
                }
            }
        }
    }
}

/**
 * Finds the pointer (James, 2026-12-19: "a button left of left click to locate
 * where the pointer is"). The phone only ever moves the pointer by relative
 * steps, so it can't know where it is; instead it is shaken quickly side to
 * side and left exactly where it was. The movement catches the eye on the
 * picture, and a Mac ("Shake mouse pointer to locate", on by default) briefly
 * shows it large. Matches the iPhone's `findPointerButton`.
 */
@Composable
private fun FindPointerButton(onTap: () -> Unit) {
    Box(
        modifier = Modifier
            .width(64.dp)
            .height(56.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(onClickLabel = "Find the pointer") { onTap() },
        contentAlignment = Alignment.Center,
    ) {
        Text("◎", color = Color.White, fontSize = 26.sp)
    }
}

/** Ten quick strokes, right and left by turn, 30 ms apart, ending where it began. */
private suspend fun shakePointer(session: ExtenderSession) {
    for (dx in floatArrayOf(90f, -180f, 180f, -180f, 180f, -180f, 180f, -180f, 180f, -90f)) {
        session.sendMouseMoveRelative(dx, 0f)
        delay(30)
    }
}

/** Opens (or puts away) the phone's keyboard; what's typed goes to the computer. */
@Composable
private fun KeyboardButton(typing: Boolean, onTap: () -> Unit) {
    Box(
        modifier = Modifier
            .width(64.dp)
            .height(56.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (typing) Color(0xFFE05504) else Color.Black.copy(alpha = 0.6f))
            .clickable(onClickLabel = if (typing) "Hide the keyboard" else "Type on the computer") { onTap() },
        contentAlignment = Alignment.Center,
    ) {
        Text("⌨", color = Color.White, fontSize = 24.sp)
    }
}

/** A large, translucent mouse button for Remote control; [active] = held down. */
@Composable
private fun MouseButton(label: String, hint: String?, active: Boolean, modifier: Modifier, onTap: () -> Unit) {
    Column(
        modifier = modifier
            .height(56.dp)
            .clip(RoundedCornerShape(12.dp))
            // Brand orange (#e05504) while held, so it's obvious the button is down.
            .background(if (active) Color(0xFFE05504) else Color.Black.copy(alpha = 0.6f))
            .clickable(onClickLabel = label) { onTap() },
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(label, color = Color.White, fontWeight = FontWeight.SemiBold)
        if (hint != null) Text(hint, color = Color.White.copy(alpha = 0.8f), fontSize = 11.sp)
    }
}

/**
 * Trackpad: the phone becomes a touchpad over a control-only (no-video) session.
 * One-finger drag moves the cursor (relative), a tap left-clicks, two-finger drag
 * scrolls, and a two-finger tap right-clicks. Explicit buttons sit below.
 */
@Composable
fun TrackpadScreen(session: InputTarget) {
    val context = LocalContext.current
    val view = LocalView.current
    // Pointer-speed multiplier, persisted app-wide so it survives reconnects. Read
    // inside the gesture loop so changes take effect without restarting pointerInput.
    var sensitivity by remember { mutableStateOf(ConnectionStore.loadSensitivity(context)) }
    // When locked, the pad ignores all touches and the buttons/slider are disabled,
    // so a stray hand can't move the cursor; only the central lock toggle stays live.
    var locked by remember { mutableStateOf(false) }
    // Click-and-drag is offered two ways: a "tap-and-a-half" gesture (tap, then
    // tap-hold-move) and the Drag-lock button below, which holds the left button
    // down so a plain one-finger move drags. dragLock is read inside the gesture
    // loop (snapshot state) so toggling it takes effect without restarting input.
    var dragLock by remember { mutableStateOf(false) }
    var lastTapUp by remember { mutableStateOf(0L) }
    val scrollDivisor = 40f
    val tapSlop = 16f
    val doubleTapWindowMs = 300L
    // A click with a little haptic tick, like a real trackpad. button: 0=L, 1=R.
    fun click(button: Int) {
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        session.sendMouseButton(button, true)
        session.sendMouseButton(button, false)
    }
    // Hold (or release) the left button so one-finger moves drag.
    fun setDragLock(on: Boolean) {
        if (on == dragLock) return
        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        session.sendMouseButton(0, on)
        dragLock = on
    }
    // Safety net: never leave a button stuck down if we navigate away mid-drag.
    DisposableEffect(Unit) {
        onDispose { if (dragLock) session.sendMouseButton(0, false) }
    }
    Column(modifier = Modifier.fillMaxSize().padding(8.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(MaterialTheme.colorScheme.surfaceVariant)
                .pointerInput(session, locked) {
                    if (locked) return@pointerInput
                    awaitEachGesture {
                        awaitFirstDown()
                        // A gesture that closely follows a tap is a "tap-and-a-half":
                        // a one-finger move turns into a drag (press now, release on lift).
                        val tapAndHalf = System.currentTimeMillis() - lastTapUp < doubleTapWindowMs
                        var moved = 0f
                        var maxPointers = 1
                        var pressedForDrag = false
                        while (true) {
                            val event = awaitPointerEvent()
                            maxPointers = maxOf(maxPointers, event.changes.count { it.pressed })
                            val pan = event.calculatePan()
                            if (pan != Offset.Zero) {
                                moved += abs(pan.x) + abs(pan.y)
                                if (maxPointers >= 2) {
                                    // Two fingers → scroll (natural direction).
                                    session.sendScroll(pan.x / scrollDivisor * sensitivity, -pan.y / scrollDivisor * sensitivity)
                                } else {
                                    // Begin a tap-and-a-half drag once the move clears the tap slop.
                                    if (tapAndHalf && !dragLock && !pressedForDrag && moved >= tapSlop) {
                                        view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                                        session.sendMouseButton(0, true)
                                        pressedForDrag = true
                                    }
                                    session.sendMouseMoveRelative(pan.x * sensitivity, pan.y * sensitivity)
                                }
                                event.changes.forEach { it.consume() }
                            }
                            if (event.changes.none { it.pressed }) break
                        }
                        when {
                            // End a tap-and-a-half drag on lift.
                            pressedForDrag -> session.sendMouseButton(0, false)
                            // Drag-lock keeps the button held across lifts — don't click, don't drop.
                            dragLock -> {}
                            // A near-stationary lift is a click (two fingers = right).
                            moved < tapSlop -> {
                                click(if (maxPointers >= 2) 1 else 0)
                                lastTapUp = System.currentTimeMillis()
                            }
                        }
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                // The lock sits in the middle of the pad — a direct tap toggles it;
                // its touches are consumed so they never move the cursor.
                LockToggle(locked = locked) { locked = !locked; if (locked) setDragLock(false) }
                Spacer(Modifier.height(16.dp))
                Text(
                    if (locked) "Locked — tap the lock to unlock"
                    else if (dragLock) "Dragging — move to drag\nTap “Drop” to release"
                    else "Trackpad\n\nDrag to move • tap to click • double-tap-drag to drag\nTwo fingers: scroll • two-finger tap: right-click",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            "Pointer speed: ${"%.1f".format(sensitivity)}×",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Slider(
            value = sensitivity,
            onValueChange = { sensitivity = it },
            onValueChangeFinished = { ConnectionStore.saveSensitivity(context, sensitivity) },
            valueRange = 0.5f..4f,
            enabled = !locked,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { click(0) }, enabled = !locked, modifier = Modifier.weight(1f)) { Text("Left click") }
            // Drag lock: hold the left button so a one-finger move drags; tap again to drop.
            if (dragLock) {
                Button(
                    onClick = { setDragLock(false) },
                    enabled = !locked,
                    colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.tertiary),
                    modifier = Modifier.weight(1f),
                ) { Text("Drop") }
            } else {
                OutlinedButton(onClick = { setDragLock(true) }, enabled = !locked, modifier = Modifier.weight(1f)) { Text("Drag") }
            }
            Button(onClick = { click(1) }, enabled = !locked, modifier = Modifier.weight(1f)) { Text("Right click") }
        }
    }
}

/**
 * "Cast to a browser": this phone joins a receiver tab's rendezvous room by
 * [code] (as the sender) and drives it. Owns the [RoomSession] lifecycle; reuses
 * [TrackpadScreen] and adds a lightweight clicker. [onExit] returns home.
 *
 * Requires the rendezvous Worker to be deployed (opensource-portal) — until then
 * it will sit on "Connecting…".
 */
@Composable
fun CastFlow(code: String, onExit: () -> Unit) {
    var session by remember { mutableStateOf<RoomSession?>(null) }
    var paired by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf("Connecting…") }
    var castMode by remember { mutableStateOf<Mode?>(null) } // TRACKPAD | CLICKER; null = picking
    // The room has closed: the controls stay up, but there is nothing to drive.
    var closed by remember(code) { mutableStateOf(false) }
    KeepScreenOn(paired && !closed)

    // Back asks before ending a cast that is running. While it is still waiting
    // for the screen, or once the room has closed, there is nothing to lose and
    // Back simply leaves. Either way it leaves as the Disconnect button does.
    var confirmEnd by remember(code) { mutableStateOf(false) }
    BackHandler { if (paired && !closed) confirmEnd = true else onExit() }
    if (confirmEnd) EndSessionDialog(onEnd = { confirmEnd = false; onExit() }, onCancel = { confirmEnd = false })

    // Open the room once; tear it down when we leave.
    DisposableEffect(code) {
        val s = RoomSession.connect(code, object : RoomSession.Listener {
            override fun onStatus(text: String) { status = text }
            override fun onPaired(peerRole: String?) { paired = true; status = "Connected" }
            override fun onPeerLeft() { paired = false; status = "Receiver left — waiting…" }
            override fun onClosed(reason: String) { closed = true; status = reason }
        })
        session = s
        onDispose { s.close() }
    }

    val s = session
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().statusBarsPadding().padding(8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Casting · $code",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                color = MaterialTheme.colorScheme.primary,
            )
            DisconnectButton(onClick = onExit)
        }

        if (s == null || !paired) {
            Column(
                modifier = Modifier.fillMaxSize().padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                CircularProgressIndicator()
                Spacer(Modifier.height(16.dp))
                Text(status, style = MaterialTheme.typography.titleMedium)
                Text("Code $code — open …/screens/receive on the screen", style = MaterialTheme.typography.bodySmall)
            }
        } else if (castMode == null) {
            CastModePicker(onPick = { m ->
                castMode = m
                s.hello(if (m == Mode.CLICKER) "clicker" else "trackpad")
            })
        } else if (castMode == Mode.CLICKER) {
            CastClickerScreen(s)
        } else {
            TrackpadScreen(s)
        }
    }
}

/** Cast control choices: only the no-video modes make sense to a browser tab. */
@Composable
fun CastModePicker(onPick: (Mode) -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("How do you want to drive it?", style = MaterialTheme.typography.titleLarge)
        Button(onClick = { onPick(Mode.TRACKPAD) }, modifier = Modifier.fillMaxWidth()) { Text("Trackpad") }
        Button(onClick = { onPick(Mode.CLICKER) }, modifier = Modifier.fillMaxWidth()) { Text("Clicker") }
    }
}

/** A minimal presentation clicker for cast mode — the buttons drive the browser
 *  receiver's slide deck (no host, so no deck preview / window focus). */
@Composable
fun CastClickerScreen(target: InputTarget) {
    Column(
        modifier = Modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
    ) {
        Text(
            "Clicker",
            style = MaterialTheme.typography.titleMedium,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button(onClick = { target.tapKey(HidKeys.PAGE_UP) }, modifier = Modifier.weight(1f).height(72.dp)) { Text("◀  Prev") }
            Button(onClick = { target.tapKey(HidKeys.PAGE_DOWN) }, modifier = Modifier.weight(1f).height(72.dp)) { Text("Next  ▶") }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button(onClick = { target.tapKey(HidKeys.HOME) }, modifier = Modifier.weight(1f)) { Text("First") }
            Button(onClick = { target.tapKey(HidKeys.END) }, modifier = Modifier.weight(1f)) { Text("Last") }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button(onClick = { target.tapKey(HidKeys.B) }, modifier = Modifier.weight(1f)) { Text("Blank") }
            Button(onClick = { target.tapKey(HidKeys.F5) }, modifier = Modifier.weight(1f)) { Text("Start (F5)") }
        }
    }
}

/** Run [block] on the UI thread (helper for posting connect results back). */
private fun runOnUi(block: () -> Unit) {
    android.os.Handler(android.os.Looper.getMainLooper()).post(block)
}

/** The addresses this phone holds a pairing with, from the Rust core's
 *  pairing file (a small text file, so reading it on a list refresh is cheap). */
private fun pairedHosts(): Set<String> =
    runCatching { ExtenderNative.nativePairedHosts() }.getOrDefault("")
        .split('\n').filter { it.isNotBlank() }.toSet()
