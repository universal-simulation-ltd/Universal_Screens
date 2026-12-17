package com.universalsim.extender

import android.content.Context
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject

/**
 * A remembered host, shown on the connect screen for quick reconnect. `mode` is a
 * [Mode] name so a quick-connect reuses how you last used this host. `os` is
 * learned from the host's HostInfo after connecting (empty until then).
 */
data class SavedConnection(
    val addr: String,
    val hostname: String = "",
    val os: String = "", // "windows" | "macos" | "linux" | ""
    val mode: String = Mode.CLICKER.name,
    val pin: Int = 0, // host pairing code (0 = none)
    val hidden: Boolean = false,
    val lastConnected: Long = 0L,
    val customName: String = "", // user-given friendly name ("" = use hostname)
)

/**
 * Persists saved connections in SharedPreferences as a JSON array, one entry per
 * `host:port`. The list is small, so each mutation does a simple load/edit/save.
 */
object ConnectionStore {
    private const val PREFS = "connections"
    private const val KEY = "saved"
    private const val KEY_SENSITIVITY = "trackpadSensitivity"
    private const val KEY_DEVICE_NAME = "deviceName"
    private const val KEY_APPEARANCE = "appearance"

    /** Light / Dark / Match my device. ⚠️ Absent means LIGHT, never "follow the
     *  system": the suite's rule is that every app opens light until the user
     *  picks otherwise. An unknown stored value also falls back to light. */
    fun loadAppearance(context: Context): Appearance =
        Appearance.fromKey(prefs(context).getString(KEY_APPEARANCE, null))

    fun saveAppearance(context: Context, value: Appearance) {
        prefs(context).edit().putString(KEY_APPEARANCE, value.key).apply()
    }

    /** This device's human-readable name, sent to the host so the extra screen this
     *  phone adds is labelled (e.g. "James's phone"). Defaults to the hardware model
     *  until the user overrides it in Advanced. Matches the iOS client. */
    fun loadDeviceName(context: Context): String =
        prefs(context).getString(KEY_DEVICE_NAME, null)?.takeIf { it.isNotBlank() } ?: Build.MODEL

    fun saveDeviceName(context: Context, value: String) {
        prefs(context).edit().putString(KEY_DEVICE_NAME, value.trim()).apply()
    }

    /** Trackpad pointer-speed multiplier, persisted app-wide (not per-host). */
    fun loadSensitivity(context: Context): Float =
        prefs(context).getFloat(KEY_SENSITIVITY, 1.6f)

    fun saveSensitivity(context: Context, value: Float) {
        prefs(context).edit().putFloat(KEY_SENSITIVITY, value).apply()
    }

    fun load(context: Context): List<SavedConnection> {
        val raw = prefs(context).getString(KEY, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                SavedConnection(
                    addr = o.getString("addr"),
                    hostname = o.optString("hostname"),
                    os = o.optString("os"),
                    mode = o.optString("mode", Mode.CLICKER.name),
                    pin = o.optInt("pin", 0),
                    hidden = o.optBoolean("hidden", false),
                    lastConnected = o.optLong("lastConnected", 0L),
                    customName = o.optString("customName"),
                )
            }
        }.getOrDefault(emptyList())
    }

    /** Insert or update the entry for [addr], stamping it most-recently-used. */
    fun remember(context: Context, addr: String, mode: String, pin: Int) {
        val list = load(context).toMutableList()
        val existing = list.find { it.addr == addr } ?: SavedConnection(addr)
        list.removeAll { it.addr == addr }
        list.add(existing.copy(mode = mode, pin = pin, hidden = false, lastConnected = System.currentTimeMillis()))
        save(context, list)
    }

    /** Record the host identity (OS + machine name) learned from HostInfo. */
    fun setIdentity(context: Context, addr: String, os: String, hostname: String) {
        val list = load(context)
        if (list.none { it.addr == addr }) return
        save(context, list.map { if (it.addr == addr) it.copy(os = os, hostname = hostname) else it })
    }

    fun setHidden(context: Context, addr: String, hidden: Boolean) {
        save(context, load(context).map { if (it.addr == addr) it.copy(hidden = hidden) else it })
    }

    /** Set (or clear, with "") the user's friendly name for a saved host. */
    fun setCustomName(context: Context, addr: String, name: String) {
        save(context, load(context).map { if (it.addr == addr) it.copy(customName = name.trim()) else it })
    }

    /** Drop the PIN saved with [addr] — "Forget this computer" — so tapping its
     *  row asks for the code instead of quietly pairing again with the old one. */
    fun clearPin(context: Context, addr: String) {
        save(context, load(context).map { if (it.addr == addr) it.copy(pin = 0) else it })
    }

    /** Replace the whole list — what a sync from the account, or an opened file of saved computers, writes back. */
    fun replaceAll(context: Context, list: List<SavedConnection>) {
        save(context, list)
    }

    /** Move the row for [from] to the address its computer is at now (found
     *  nearby under the same name). A row already at [to] is folded into it. */
    fun readdress(context: Context, from: String, to: String) {
        if (from == to) return
        val list = load(context)
        val entry = list.find { it.addr == from } ?: return
        save(context, list.filterNot { it.addr == from || it.addr == to } + entry.copy(addr = to))
    }

    fun delete(context: Context, addr: String) {
        save(context, load(context).filterNot { it.addr == addr })
    }

    private fun save(context: Context, list: List<SavedConnection>) {
        val arr = JSONArray()
        list.forEach { c ->
            arr.put(
                JSONObject()
                    .put("addr", c.addr)
                    .put("hostname", c.hostname)
                    .put("os", c.os)
                    .put("mode", c.mode)
                    .put("pin", c.pin)
                    .put("hidden", c.hidden)
                    .put("lastConnected", c.lastConnected)
                    .put("customName", c.customName),
            )
        }
        prefs(context).edit().putString(KEY, arr.toString()).apply()
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}

/** A glyph standing in for the host's OS, shown on saved-connection rows. */
fun deviceEmoji(os: String): String = when (os.lowercase()) {
    "windows" -> "🪟" // 🪟
    "macos", "mac" -> "🍏" // 🍎
    "linux" -> "🐧" // 🐧
    else -> "🖥️" // 🖥️
}

/** A friendly stand-in name for a saved host when neither a custom name nor a
 *  machine name is known yet — derived from the host OS (e.g. "Windows device").
 *  Used for the top line of a saved-host row so it never falls back to the IP. */
fun deviceFallback(os: String): String = when (os.lowercase()) {
    "windows" -> "Windows device"
    "macos", "mac" -> "Apple device"
    "linux" -> "Linux device"
    "ios" -> "iOS device"
    "android" -> "Android device"
    else -> "Saved host"
}

/** Short human label for a stored [Mode] name; falls back to the raw text for an
 *  empty/unknown mode (matches iOS's `modeLabel`). Covers all five modes — the old
 *  version rendered raw enum names for Trackpad / Second screen. */
fun modeLabel(mode: String): String =
    runCatching { Mode.valueOf(mode).label() }.getOrDefault(mode)
