package com.universalsim.extender

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/**
 * The Universal ID row under Advanced, and the dialog behind it (James,
 * 2026-09-17). Signed out it offers "Sign in"; signed in it names the account
 * and offers sign-out.
 *
 * The copy says plainly that connecting never needs an account. Screens is a
 * LAN tool first — it is used on networks with no route out as a matter of
 * course — and a sign-in that looked compulsory would be a reason not to use
 * it. Signed in, the dialog offers "Sync saved computers to my account" —
 * unticked until the person ticks it; until then nothing is uploaded. See
 * Account.kt.
 */
@Composable
fun AccountRow(onSynced: () -> Unit = {}) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var email by remember { mutableStateOf(Account.email(context)) }
    var open by remember { mutableStateOf(false) }

    // A Tune this app row (TuneApp.kt): who is signed in, or Sign in.
    TuneRow(
        title = email ?: "Sign in",
        icon = R.drawable.sym_account_circle,
        subtitle = if (email != null) "Signed in with your Universal ID" else "Optional. Keeps your saved computers on every device, if you choose.",
        onClick = { open = true },
    )

    // Opening the app (and signing in) merges this phone's machines with the
    // account's — only when sync is ticked. Otherwise this sends nothing.
    LaunchedEffect(email) {
        // `true` means the merged list differs from what was on screen, so the
        // caller repaints — without this a machine pulled from the account only
        // appeared after something else happened to reload the list.
        if (email != null && Account.syncSaved(context)) onSynced()
    }

    if (open) {
        AccountDialog(
            email = email,
            onDismiss = { open = false },
            onSignedIn = { email = Account.email(context) },
            onSynced = onSynced,
            onSignOut = {
                scope.launch {
                    Account.signOut(context)
                    email = null
                }
            },
        )
    }
}

/** Two stages: the address, then the code it was emailed. */
@Composable
private fun AccountDialog(
    email: String?,
    onDismiss: () -> Unit,
    onSignedIn: () -> Unit,
    onSignOut: () -> Unit,
    onSynced: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var address by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var stage by remember { mutableStateOf("email") }
    var message by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var sync by remember { mutableStateOf(Account.syncEnabled(context)) }
    var syncNote by remember { mutableStateOf<String?>(null) }
    // An account with an authenticator app, signed in with the emailed code
    // only: its code is owed before anything syncs (platform 0343).
    var twoStep by remember { mutableStateOf("clear") }
    var totp by remember { mutableStateOf("") }
    LaunchedEffect(email) { twoStep = if (email != null) Account.twoStepState(context) else "clear" }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (email != null) "Your Universal ID" else "Sign in") },
        text = {
            Column {
                Text(
                    if (email != null) {
                        "Signed in as $email."
                    } else {
                        "Sign in with your Universal ID, the same account as every other UNI·SIM " +
                            "app. Connecting never needs an account."
                    },
                    style = MaterialTheme.typography.bodySmall,
                )
                if (email != null && twoStep == "due") {
                    Spacer(Modifier.height(12.dp))
                    OutlinedTextField(
                        value = totp,
                        onValueChange = { totp = it.filter { c -> c.isDigit() }.take(6) },
                        label = { Text("Code from your authenticator app") },
                        singleLine = true,
                    )
                    TextButton(
                        enabled = !busy && totp.length == 6,
                        onClick = {
                            busy = true
                            message = null
                            scope.launch {
                                try {
                                    Account.enterTwoStepCode(context, totp)
                                    totp = ""
                                    twoStep = Account.twoStepState(context)
                                    syncNote = if (Account.syncEnabled(context)) "Code accepted. Your saved computers are syncing." else "Code accepted."
                                    // The account's list, now that it is readable — no restart.
                                    if (Account.syncSaved(context)) onSynced()
                                } catch (e: Exception) {
                                    message = e.message ?: "That code was not accepted."
                                } finally {
                                    busy = false
                                }
                            }
                        },
                    ) { Text("Verify") }
                }
                if (email != null) {
                    Spacer(Modifier.height(12.dp))
                    // Off by default: until this is ticked no saved machine
                    // leaves the phone. Unticking deletes what was uploaded.
                    Row(
                        verticalAlignment = Alignment.Top,
                        modifier = Modifier.toggleable(
                            value = sync,
                            enabled = !busy && twoStep != "due",
                            role = Role.Checkbox,
                            onValueChange = { on ->
                                sync = on
                                busy = true
                                syncNote = null
                                scope.launch {
                                    val ok = Account.setSyncEnabled(context, on)
                                    syncNote = if (on) {
                                        if (ok) onSynced()
                                        "Your saved computers now sync to this account."
                                    } else if (ok) {
                                        "Sync is off. Your saved computers were removed from your account and stay on this phone."
                                    } else {
                                        "Sync is off. They will be removed from your account the next time this phone is online."
                                    }
                                    busy = false
                                }
                            },
                        ),
                    ) {
                        Checkbox(checked = sync, onCheckedChange = null, enabled = !busy && twoStep != "due")
                        Spacer(Modifier.width(8.dp))
                        Column {
                            Text("Sync saved computers to my account", style = MaterialTheme.typography.bodyMedium)
                            Text(
                                "Sends each saved computer's network address, name, operating system and " +
                                    "your nickname for it, so your other devices know them. Never your PIN. " +
                                    "Turning this off deletes them from your account.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    syncNote?.let {
                        Spacer(Modifier.height(8.dp))
                        Text(it, style = MaterialTheme.typography.bodySmall)
                    }
                }
                message?.let {
                    Spacer(Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                }
                if (email == null) {
                    Spacer(Modifier.height(12.dp))
                    if (stage == "email") {
                        OutlinedTextField(
                            value = address,
                            onValueChange = { address = it },
                            label = { Text("Email address") },
                            singleLine = true,
                        )
                    } else {
                        OutlinedTextField(
                            value = code,
                            onValueChange = { code = it.filter { c -> c.isDigit() }.take(6) },
                            label = { Text("Your code") },
                            singleLine = true,
                        )
                    }
                }
            }
        },
        confirmButton = {
            if (email != null) {
                TextButton(onClick = { onSignOut(); onDismiss() }) { Text("Sign out") }
            } else {
                TextButton(
                    enabled = !busy,
                    onClick = {
                        busy = true
                        message = null
                        scope.launch {
                            try {
                                if (stage == "email") {
                                    Account.sendCode(address)
                                    stage = "code"
                                    message = "We emailed a 6-digit code to ${address.trim()}."
                                } else {
                                    Account.verifyCode(context, address, code)
                                    onSignedIn()
                                    // An authenticator app on the account: stay open for its code.
                                    if (Account.twoStepState(context) == "due") {
                                        twoStep = "due"
                                        syncNote = "This account uses an authenticator app. Enter its code to finish signing in."
                                    } else {
                                        onDismiss()
                                    }
                                }
                            } catch (e: Exception) {
                                message = e.message ?: "Sign-in failed."
                            } finally {
                                busy = false
                            }
                        }
                    },
                ) {
                    Text(if (stage == "email") "Email me a code" else "Sign in")
                }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Close") } },
    )
}
