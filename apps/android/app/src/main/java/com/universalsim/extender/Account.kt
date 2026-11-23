package com.universalsim.extender

import android.content.Context
import android.util.Base64
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * A Universal ID on the phone — sign in, stay signed in, and (only if the
 * person ticks "Sync saved computers to my account") let the saved machines
 * follow the account.
 *
 * The browser client's `apps/web/src/account.js` is the same thing in the same
 * order; keep the two in step. GoTrue's REST API written out by hand, because
 * Screens has no `@unisim/sdk` on any client:
 *
 *   POST /auth/v1/otp     { email, create_user: false }   → code emailed
 *   POST /auth/v1/verify  { email, token, type: email }   → session
 *   POST /auth/v1/token?grant_type=refresh_token          → fresh session
 *
 * **LOGIN ONLY.** A Universal ID is created on the hub (app.unisim.co.uk),
 * never here, so a typo cannot mint a stray account.
 *
 * ⚠️ **The PIN is never uploaded.** `SavedConnection` on this client DOES hold
 * a pin — unlike the browser's — and `screens_saved_hosts` (migration 0178) has
 * no column for it, deliberately: it is the Noise pre-shared key. Every mapping
 * below names its fields one by one for exactly that reason. Do not replace one
 * with a whole-object serialiser. `mode` and `hidden` are this client's own and
 * stay local too.
 *
 * ⚠️ **Sync is opt-in and off by default.** Signing in alone uploads nothing:
 * until the box is ticked, `syncSaved`, `remember` and `forget` make no request
 * and the list stays on this phone. Unticking it stops syncing and deletes the
 * rows already uploaded for this account.
 *
 * ⚠️ **An account with an authenticator app enters its code here too**
 * (2026-11-23). The emailed code alone is an aal1 sign-in, and since platform
 * 0343 `screens_saved_hosts` is refused to an aal1 session whose account has a
 * verified authenticator. A refused read comes back EMPTY, not as an error, so
 * sync took "nothing in the account" as true and turning sync off reported the
 * rows deleted when nothing had been. `twoStepState` says whether the code is
 * owed, every saved-hosts call waits until it is "clear", and
 * `enterTwoStepCode` makes the session aal2 (GoTrue's factor challenge +
 * verify). `account.js` does the same.
 *
 * ⚠️ Signing in is optional and changes nothing about connecting. Screens is
 * used on networks with no route out as a matter of course, so every call here
 * is best-effort and silent.
 */
object Account {
    private const val SUPABASE_URL = "https://rygfxgalojojppxmhddo.supabase.co"
    private const val SUPABASE_ANON =
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6InJ5Z2Z4Z2Fsb2pvanBweG1oZGRvIiwicm9sZSI6ImFub24iLCJpYXQiOjE3Nzg3NTY4MjUsImV4cCI6MjA5NDMzMjgyNX0.hLy_vt9vY_rdPKF3nL32yAuMCD604E3CH5VM7D7CaNE"

    private const val PREFS = "unisim_suite"
    private const val KEY_ACCESS = "auth:access"
    private const val KEY_REFRESH = "auth:refresh"
    private const val KEY_EXPIRES = "auth:expires"
    private const val KEY_EMAIL = "auth:email"
    private const val KEY_USER = "auth:user"
    /** The account's verified authenticator-app factor id; "" none; absent = not known yet. */
    private const val KEY_TOTP = "auth:totp-factor"
    /** true once the person has ticked "Sync saved computers to my account". */
    private const val KEY_SYNC = "screens:sync-saved"
    /** The account id whose uploaded rows still need deleting, because sync
     *  was turned off while the delete could not get through. */
    private const val KEY_PURGE = "screens:sync-purge-pending"

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** The signed-in address, or null. Reads storage only. */
    fun email(context: Context): String? =
        prefs(context).getString(KEY_EMAIL, null)?.takeIf { it.isNotBlank() }

    fun userId(context: Context): String? =
        prefs(context).getString(KEY_USER, null)?.takeIf { it.isNotBlank() }

    /** Whether saved machines sync to the account. Off unless ticked. */
    fun syncEnabled(context: Context): Boolean = prefs(context).getBoolean(KEY_SYNC, false)

    private fun store(context: Context, session: JSONObject?) {
        val e = prefs(context).edit()
        if (session == null) {
            // The sync choice belongs to whoever made it: the next account to
            // sign in here starts with it off.
            e.remove(KEY_ACCESS).remove(KEY_REFRESH).remove(KEY_EXPIRES).remove(KEY_EMAIL).remove(KEY_USER)
                .remove(KEY_TOTP).remove(KEY_SYNC)
        } else {
            val user = session.optJSONObject("user")
            e.putString(KEY_ACCESS, session.optString("access_token"))
                .putString(KEY_REFRESH, session.optString("refresh_token"))
                // A minute of slack, so nothing is sent with a token about to expire.
                .putLong(KEY_EXPIRES, System.currentTimeMillis() + (session.optLong("expires_in", 3600) - 60) * 1000)
            if (user != null) {
                e.putString(KEY_EMAIL, user.optString("email")).putString(KEY_USER, user.optString("id"))
                    .putString(KEY_TOTP, totpOf(user))
            }
        }
        e.apply()
    }

    /** The account's verified authenticator-app factor id, or "" when it has none. */
    private fun totpOf(user: JSONObject): String {
        val factors = user.optJSONArray("factors") ?: return ""
        for (i in 0 until factors.length()) {
            val f = factors.optJSONObject(i) ?: continue
            if (f.optString("status") == "verified" && f.optString("factor_type") == "totp") return f.optString("id")
        }
        return ""
    }

    /** The `aal` claim of a token GoTrue gave us — decoding only, nothing is trusted. */
    private fun aalOf(token: String?): String = runCatching {
        val part = token!!.split('.')[1]
        val json = String(Base64.decode(part, Base64.URL_SAFE or Base64.NO_PADDING or Base64.NO_WRAP))
        JSONObject(json).optString("aal")
    }.getOrDefault("")

    /** POST to GoTrue. Returns the body, or throws with GoTrue's own message. */
    private fun auth(path: String, body: String, token: String? = null): JSONObject {
        val conn = (URL("$SUPABASE_URL/auth/v1/$path").openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            connectTimeout = 15_000
            readTimeout = 15_000
            doOutput = true
            setRequestProperty("apikey", SUPABASE_ANON)
            setRequestProperty("Content-Type", "application/json")
            token?.let { setRequestProperty("Authorization", "Bearer $it") }
        }
        conn.outputStream.use { it.write(body.toByteArray()) }
        val ok = conn.responseCode in 200..299
        val text = (if (ok) conn.inputStream else conn.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
        conn.disconnect()
        val json = runCatching { JSONObject(text) }.getOrDefault(JSONObject())
        if (!ok) {
            val msg = json.optString("error_description").ifBlank { json.optString("msg") }
                .ifBlank { json.optString("message") }.ifBlank { "Sign-in failed (${conn.responseCode})" }
            throw IllegalStateException(msg)
        }
        return json
    }

    /** Email a 6-digit code to an existing Universal ID. */
    suspend fun sendCode(email: String) = withContext(Dispatchers.IO) {
        try {
            auth("otp", JSONObject().put("email", email.trim()).put("create_user", false).toString())
            Unit
        } catch (e: IllegalStateException) {
            // With create_user false, GoTrue answers an unknown address with
            // "Signups not allowed for otp". Say what that means here.
            if (e.message?.contains("not allowed", ignoreCase = true) == true) {
                throw IllegalStateException(
                    "No Universal ID for that email. Create one free at app.unisim.co.uk, then sign in here.",
                )
            }
            throw e
        }
    }

    /** Exchange the emailed code for a session. */
    suspend fun verifyCode(context: Context, email: String, code: String) = withContext(Dispatchers.IO) {
        val session = auth(
            "verify",
            JSONObject().put("email", email.trim()).put("token", code.trim()).put("type", "email").toString(),
        )
        if (session.optString("access_token").isBlank()) throw IllegalStateException("That code was not accepted.")
        store(context, session)
    }

    /** A usable access token, refreshing when due. Null when signed out. */
    suspend fun accessToken(context: Context): String? = withContext(Dispatchers.IO) {
        val p = prefs(context)
        val refresh = p.getString(KEY_REFRESH, null) ?: return@withContext null
        val access = p.getString(KEY_ACCESS, null)
        if (access != null && p.getLong(KEY_EXPIRES, 0) > System.currentTimeMillis()) return@withContext access
        try {
            val next = auth("token?grant_type=refresh_token", JSONObject().put("refresh_token", refresh).toString())
            store(context, next)
            next.optString("access_token").takeIf { it.isNotBlank() }
        } catch (_: Exception) {
            // A refused refresh means the session is gone for good (signed out
            // elsewhere, account deleted) — don't keep a dead one.
            store(context, null)
            null
        }
    }

    /**
     * Does the signed-in session still owe its two-step code? "clear" (nothing
     * owed, or signed out), "due" (an authenticator app, and this session is
     * aal1) or "unknown" (couldn't ask; every sync treats it as "not yet").
     */
    suspend fun twoStepState(context: Context): String = withContext(Dispatchers.IO) {
        val token = accessToken(context) ?: return@withContext "clear"
        val p = prefs(context)
        if (!p.contains(KEY_TOTP)) {
            // A session from before this check: ask once whether the account
            // has an authenticator, and keep the answer with the session.
            val user = runCatching {
                val conn = (URL("$SUPABASE_URL/auth/v1/user").openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 15_000
                    setRequestProperty("apikey", SUPABASE_ANON)
                    setRequestProperty("Authorization", "Bearer $token")
                }
                val ok = conn.responseCode in 200..299
                val text = if (ok) conn.inputStream.bufferedReader().use { it.readText() } else null
                conn.disconnect()
                text?.let { JSONObject(it) }
            }.getOrNull() ?: return@withContext "unknown"
            p.edit().putString(KEY_TOTP, totpOf(user)).apply()
        }
        val factor = p.getString(KEY_TOTP, "") ?: ""
        if (factor.isNotBlank() && aalOf(p.getString(KEY_ACCESS, null)) != "aal2") "due" else "clear"
    }

    /** Enter the code from the authenticator app: the session becomes aal2. */
    suspend fun enterTwoStepCode(context: Context, code: String) = withContext(Dispatchers.IO) {
        val token = accessToken(context) ?: throw IllegalStateException("Sign in first.")
        val factor = prefs(context).getString(KEY_TOTP, "") ?: ""
        if (factor.isBlank()) throw IllegalStateException("This account has no authenticator app.")
        try {
            val challenge = auth("factors/$factor/challenge", "{}", token)
            val session = auth(
                "factors/$factor/verify",
                JSONObject().put("challenge_id", challenge.optString("id")).put("code", code.trim()).toString(),
                token,
            )
            if (session.optString("access_token").isBlank()) throw IllegalStateException("That code was not accepted.")
            store(context, session)
        } catch (e: IllegalStateException) {
            if (Regex("invalid|mfa_verification|expired", RegexOption.IGNORE_CASE).containsMatchIn(e.message ?: "")) {
                throw IllegalStateException("That code was not accepted. Use the current code from your authenticator app.")
            }
            throw e
        }
    }

    /** Only an account that owes nothing may touch its saved computers. */
    private suspend fun mayTouchSaved(context: Context): Boolean = twoStepState(context) == "clear"

    suspend fun signOut(context: Context) = withContext(Dispatchers.IO) {
        val token = prefs(context).getString(KEY_ACCESS, null)
        store(context, null)
        if (token != null) {
            runCatching {
                val conn = (URL("$SUPABASE_URL/auth/v1/logout").openConnection() as HttpURLConnection).apply {
                    requestMethod = "POST"
                    connectTimeout = 10_000
                    setRequestProperty("apikey", SUPABASE_ANON)
                    setRequestProperty("Authorization", "Bearer $token")
                }
                conn.responseCode
                conn.disconnect()
            }
        }
        Unit
    }

    /** An authorised REST call. Null when signed out or the call fails. */
    private fun rest(token: String, path: String, method: String = "GET", body: String? = null, prefer: String? = null): String? =
        runCatching {
            val conn = (URL("$SUPABASE_URL/rest/v1/$path").openConnection() as HttpURLConnection).apply {
                requestMethod = method
                connectTimeout = 15_000
                readTimeout = 15_000
                setRequestProperty("apikey", SUPABASE_ANON)
                setRequestProperty("Authorization", "Bearer $token")
                setRequestProperty("Content-Type", "application/json")
                prefer?.let { setRequestProperty("Prefer", it) }
                if (body != null) doOutput = true
            }
            if (body != null) conn.outputStream.use { it.write(body.toByteArray()) }
            val ok = conn.responseCode in 200..299
            val text = if (ok) conn.inputStream.bufferedReader().use { it.readText() } else null
            conn.disconnect()
            text
        }.getOrNull()

    /** The five fields that may leave the device. NOT pin, mode or hidden. */
    private fun row(userId: String, c: SavedConnection): JSONObject = JSONObject()
        .put("user_id", userId)
        .put("addr", c.addr)
        .put("hostname", c.hostname)
        .put("os", c.os)
        .put("custom_name", c.customName)
        .put("last_connected", iso(c.lastConnected))

    private fun iso(ms: Long): String {
        val millis = if (ms > 0) ms else System.currentTimeMillis()
        return java.time.Instant.ofEpochMilli(millis).toString()
    }

    /**
     * Merge this phone's saved machines with the account's — most recently
     * connected wins per address — write back whatever the account was missing,
     * and save the result. Returns true when the list changed.
     *
     * ⚠️ A remote row never overwrites this phone's `pin`, `mode` or `hidden`:
     * they are not synced, and losing the pin would mean retyping it to
     * reconnect to a machine the phone already knew.
     */
    suspend fun syncSaved(context: Context): Boolean = withContext(Dispatchers.IO) {
        retryPurge(context)
        if (!syncEnabled(context)) return@withContext false
        // Owing the two-step code, the read would come back empty and every
        // machine on this phone would look new to the account.
        if (!mayTouchSaved(context)) return@withContext false
        val token = accessToken(context) ?: return@withContext false
        val userId = userId(context) ?: return@withContext false
        val body = rest(token, "screens_saved_hosts?select=addr,hostname,os,custom_name,last_connected")
            ?: return@withContext false

        val local = ConnectionStore.load(context)
        val merged = LinkedHashMap<String, SavedConnection>()
        local.forEach { merged[it.addr] = it }

        runCatching {
            val arr = JSONArray(body)
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                val addr = o.getString("addr")
                val remoteAt = runCatching { java.time.Instant.parse(o.getString("last_connected")).toEpochMilli() }
                    .getOrDefault(0L)
                val mine = merged[addr]
                if (mine == null) {
                    merged[addr] = SavedConnection(
                        addr = addr,
                        hostname = o.optString("hostname"),
                        os = o.optString("os"),
                        customName = o.optString("custom_name"),
                        lastConnected = remoteAt,
                    )
                } else if (remoteAt > mine.lastConnected) {
                    // Labels from the account, pin/mode/hidden kept from here.
                    merged[addr] = mine.copy(
                        hostname = o.optString("hostname").ifBlank { mine.hostname },
                        os = o.optString("os").ifBlank { mine.os },
                        customName = o.optString("custom_name"),
                        lastConnected = remoteAt,
                    )
                }
            }
        }

        // Whatever the account did not have, or had staler than this phone.
        val remoteAddrs = runCatching {
            val arr = JSONArray(body)
            (0 until arr.length()).associate {
                val o = arr.getJSONObject(it)
                o.getString("addr") to (runCatching { java.time.Instant.parse(o.getString("last_connected")).toEpochMilli() }.getOrDefault(0L))
            }
        }.getOrDefault(emptyMap())
        val push = local.filter { (remoteAddrs[it.addr] ?: -1) < it.lastConnected }
        if (push.isNotEmpty()) {
            val arr = JSONArray()
            push.forEach { arr.put(row(userId, it)) }
            rest(
                token, "screens_saved_hosts?on_conflict=user_id,addr",
                method = "POST", body = arr.toString(), prefer = "resolution=merge-duplicates",
            )
        }

        val result = merged.values.sortedByDescending { it.lastConnected }
        ConnectionStore.replaceAll(context, result)
        result != local
    }

    /** Save (or refresh) one machine against the account. No-op signed out or
     *  with sync off. */
    suspend fun remember(context: Context, addr: String) = withContext(Dispatchers.IO) {
        if (!syncEnabled(context) || !mayTouchSaved(context)) return@withContext
        val token = accessToken(context) ?: return@withContext
        val userId = userId(context) ?: return@withContext
        val c = ConnectionStore.load(context).find { it.addr == addr } ?: return@withContext
        rest(
            token, "screens_saved_hosts?on_conflict=user_id,addr",
            method = "POST", body = JSONArray().put(row(userId, c)).toString(),
            prefer = "resolution=merge-duplicates",
        )
        Unit
    }

    /** Drop one machine from the account. No-op signed out or with sync off. */
    suspend fun forget(context: Context, addr: String) = withContext(Dispatchers.IO) {
        if (!syncEnabled(context) || !mayTouchSaved(context)) return@withContext
        val token = accessToken(context) ?: return@withContext
        rest(token, "screens_saved_hosts?addr=eq.${URLEncoder.encode(addr, "UTF-8")}", method = "DELETE")
        Unit
    }

    /** Delete every saved machine uploaded for the signed-in account. True when
     *  the server confirmed it. Row-Level Security limits it to this account's
     *  rows; the filter is there because PostgREST refuses an unfiltered delete. */
    private fun deleteAllSaved(token: String, userId: String): Boolean =
        rest(token, "screens_saved_hosts?user_id=eq.${URLEncoder.encode(userId, "UTF-8")}", method = "DELETE") != null

    /** Finish a delete that could not get through when sync was turned off. */
    private suspend fun retryPurge(context: Context) {
        val pending = prefs(context).getString(KEY_PURGE, null) ?: return
        if (userId(context) != pending) return
        // Owing the code, the delete would "succeed" on no rows: keep it pending.
        if (!mayTouchSaved(context)) return
        val token = accessToken(context) ?: return
        if (deleteAllSaved(token, pending)) prefs(context).edit().remove(KEY_PURGE).apply()
    }

    /**
     * Turn sync on or off. ON merges at once; the result is true when the list
     * on this phone changed. OFF stops every upload and deletes the rows
     * already in the account; the result is true when that delete went through
     * (otherwise it is retried on a later sync).
     */
    suspend fun setSyncEnabled(context: Context, on: Boolean): Boolean = withContext(Dispatchers.IO) {
        if (on) {
            prefs(context).edit().putBoolean(KEY_SYNC, true).remove(KEY_PURGE).apply()
            return@withContext syncSaved(context)
        }
        prefs(context).edit().remove(KEY_SYNC).apply()
        val userId = userId(context) ?: return@withContext false
        val token = accessToken(context)
        // Owing the two-step code, the delete would "succeed" on no rows. Not
        // deleted yet: it stays pending and finishes once the code is in.
        val deleted = token != null && mayTouchSaved(context) && deleteAllSaved(token, userId)
        if (deleted) prefs(context).edit().remove(KEY_PURGE).apply()
        else prefs(context).edit().putString(KEY_PURGE, userId).apply()
        deleted
    }
}

/**
 * For the fire-and-forget mirrors — remembering or forgetting a machine against
 * the account as the user does it here. Deliberately NOT a composable's scope:
 * the write must not be cancelled because the screen it started from went away,
 * and `SupervisorJob` keeps one failed call from taking the next one with it.
 */
val accountScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
