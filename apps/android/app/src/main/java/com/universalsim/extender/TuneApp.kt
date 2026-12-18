package com.universalsim.extender

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Tune this app (James, 2026-12-12: "the settings and knowledge base should be
 * in a tune this app page"), the suite's one place for an app's settings: this
 * phone's name, Appearance, Language, Universal ID, the saved-computers file,
 * then Advanced ▸ Knowledge base / About this app, and Reset to defaults. The
 * home screen's Advanced keeps only the manual ways to connect.
 *
 * Settings save as they change; the cross (or Back) closes the page.
 */
@Composable
fun TuneScreen(onClose: () -> Unit) {
    val context = LocalContext.current
    val appearance = LocalAppearance.current
    var deviceName by remember { mutableStateOf(ConnectionStore.loadDeviceName(context)) }
    var language by remember { mutableStateOf(Knowledge.language(context)) }
    var showAbout by remember { mutableStateOf(false) }
    var showKnowledge by remember { mutableStateOf(false) }
    var saved by remember { mutableStateOf(ConnectionStore.load(context)) }
    BackHandler(onBack = onClose)

    // Saved computers as a file (SavedFile.kt): the system's own save and open
    // pickers, so the file can go anywhere the phone can put one. The note under
    // the rows says what happened; an error is in the error colour.
    val fileScope = rememberCoroutineScope()
    var fileNote by remember { mutableStateOf<Pair<String, Boolean>?>(null) }
    val saveFileLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument(SavedFile.MIME),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val list = ConnectionStore.load(context)
        fileScope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(uri, "wt")!!.use {
                        it.write(SavedFile.pack(list).toByteArray(Charsets.UTF_8))
                    }
                }.isSuccess
            }
            fileNote = if (ok) {
                val n = if (list.size == 1) "1 computer" else "${list.size} computers"
                "Saved $n to the file. PINs are never in it." to false
            } else {
                "The file could not be saved. Try another place." to true
            }
        }
    }
    val openFileLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        fileScope.launch {
            // Read at most one byte past the cap, so a huge file is refused
            // without loading it.
            val text = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openInputStream(uri)!!.use { input ->
                        val bytes = input.readNBytesCompat(SavedFile.MAX_BYTES + 1)
                        if (bytes.size > SavedFile.MAX_BYTES) null else String(bytes, Charsets.UTF_8)
                    }
                }
            }
            val body = text.getOrNull()
            fileNote = when {
                text.isFailure -> SavedFile.errorText("damaged") to true
                body == null -> SavedFile.errorText("too-big") to true
                else -> when (val r = SavedFile.read(body)) {
                    is SavedFile.Opened.Failed -> r.message to true
                    is SavedFile.Opened.Ok -> {
                        val m = SavedFile.merge(ConnectionStore.load(context), r.machines)
                        ConnectionStore.replaceAll(context, m.list)
                        saved = ConnectionStore.load(context)
                        // Signed in with sync on, the account gets them too
                        // (no-op otherwise; see Account.kt).
                        if (m.added > 0 || m.updated > 0) {
                            fileScope.launch { Account.syncSaved(context) }
                        }
                        var line = when {
                            m.added == 0 && m.updated == 0 -> "You already had every computer in that file."
                            m.updated == 0 -> if (m.added == 1) "Added 1 computer." else "Added ${m.added} computers."
                            else -> (if (m.added == 1) "Added 1 computer" else "Added ${m.added} computers") +
                                ", updated ${m.updated}."
                        }
                        if (r.skipped > 0) {
                            line += if (r.skipped == 1) " 1 entry was not readable and left out."
                            else " ${r.skipped} entries were not readable and left out."
                        }
                        line to false
                    }
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            modifier = Modifier.widthIn(max = 520.dp).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Tune this app",
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .clickable(onClick = onClose),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.sym_close),
                        contentDescription = "Close",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }

            SectionLabel("This phone", Modifier.padding(top = 8.dp))
            GroupedCard {
                Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilledField(
                        value = deviceName,
                        onValueChange = { deviceName = it; ConnectionStore.saveDeviceName(context, it) },
                        placeholder = android.os.Build.MODEL,
                        leading = R.drawable.sym_smartphone,
                    )
                    Text(
                        "The name of the screen this phone adds on your computer.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = 4.dp),
                    )
                }
            }

            SectionLabel("Look", Modifier.padding(top = 8.dp))
            GroupedCard {
                TunePickerRow(
                    title = "Appearance",
                    icon = R.drawable.sym_contrast,
                    options = Appearance.entries.map { it to it.label },
                    selected = appearance.current,
                    onPick = { appearance.set(it) },
                )
                RowDivider()
                TunePickerRow(
                    title = Knowledge.words(language).language,
                    icon = R.drawable.sym_language,
                    options = Knowledge.LANGUAGES,
                    selected = language,
                    onPick = { language = it; Knowledge.saveLanguage(context, it) },
                )
            }

            SectionLabel("Universal ID", Modifier.padding(top = 8.dp))
            GroupedCard {
                // Optional, and nothing about connecting needs it. Saved machines
                // follow the account only if "Sync saved computers to my account"
                // is ticked in its dialog (off by default). See Account.kt.
                AccountRow(onSynced = { saved = ConnectionStore.load(context) })
            }

            SectionLabel("Saved computers", Modifier.padding(top = 8.dp))
            GroupedCard {
                if (saved.isNotEmpty()) {
                    TuneRow(
                        title = "Save them to a file",
                        icon = R.drawable.sym_save,
                        subtitle = "To move them to another phone or browser. PINs are never in it.",
                        onClick = { saveFileLauncher.launch(SavedFile.fileName()) },
                    )
                    RowDivider()
                }
                TuneRow(
                    title = "Open a file of saved computers",
                    icon = R.drawable.sym_folder_open,
                    onClick = { openFileLauncher.launch(arrayOf(SavedFile.MIME, "text/plain", "application/octet-stream")) },
                )
            }
            fileNote?.let { (text, bad) ->
                Text(
                    text,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (bad) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(start = 4.dp),
                )
            }

            // Advanced ▸ Knowledge base / About this app: the suite's menu shape.
            SectionLabel("Advanced", Modifier.padding(top = 8.dp))
            GroupedCard {
                TuneRow(title = Knowledge.words(language).title, icon = R.drawable.sym_menu_book, onClick = { showKnowledge = true })
                RowDivider()
                TuneRow(title = "About this app", icon = R.drawable.sym_info, onClick = { showAbout = true })
            }

            GroupedCard(Modifier.padding(top = 16.dp)) {
                TuneRow(
                    title = "Reset to defaults",
                    icon = R.drawable.sym_restart_alt,
                    subtitle = "This phone's name, Appearance and Language. Saved computers stay.",
                    chevron = false,
                    onClick = {
                        ConnectionStore.saveDeviceName(context, "")
                        deviceName = ConnectionStore.loadDeviceName(context)
                        appearance.set(Appearance.LIGHT)
                        Knowledge.clearLanguage(context)
                        language = Knowledge.language(context)
                        // The welcome card shows again at the next launch.
                        Welcome.reset(context)
                    },
                )
            }
        }
    }
    if (showAbout) AboutAppDialog(onDismiss = { showAbout = false })
    if (showKnowledge) KnowledgeBaseDialog(onDismiss = { showKnowledge = false; language = Knowledge.language(context) })
}
