package com.universalsim.extender

import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalContext
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.annotation.DrawableRes
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.LaunchedEffect
import kotlinx.coroutines.delay
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowRight
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/*
 * The iPhone app's look, in Compose (James, 2026-12-12: "Update Android app for
 * screens to be like the Apple app, it's a lot nicer"). The Swift views are the
 * spec: a grouped grey page (`colorScheme.background`), white cards with 16dp
 * corners and no tint, an orange-tinted 44dp tile holding an orange symbol, small
 * grey capitals over each group, and grey disclosure links with a chevron.
 */

/** The orange tint behind a row's symbol: the iPhone's `brandOrange.opacity(0.12)`. */
private val TileTint = BrandOrange.copy(alpha = 0.12f)

/** A white card on the grey page, as `secondarySystemGroupedBackground` on iOS. */
@Composable
fun GroupedCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surface,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(content = content)
    }
}

/** The small grey capitals over a group ("NEARBY", "SAVED COMPUTERS"). */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text.uppercase(),
        style = MaterialTheme.typography.labelMedium,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.4.sp,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = modifier.fillMaxWidth().padding(start = 4.dp),
    )
}

/** The rounded orange-tinted square holding a row's symbol or emoji. */
@Composable
fun IconTile(@DrawableRes icon: Int? = null, emoji: String? = null, size: Int = 44) {
    Box(
        modifier = Modifier
            .size(size.dp)
            .clip(RoundedCornerShape((size * 0.27f).dp))
            .background(TileTint),
        contentAlignment = Alignment.Center,
    ) {
        when {
            icon != null -> Icon(painterResource(icon), contentDescription = null, tint = BrandOrange, modifier = Modifier.size((size * 0.55f).dp))
            emoji != null -> Text(emoji, fontSize = (size / 2).sp)
        }
    }
}

/** The grey "Advanced ›" / "More options ›" link that opens a fold. */
@Composable
fun DisclosureLink(text: String, open: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .focusRing(8.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(text, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Icon(
            if (open) Icons.Filled.KeyboardArrowDown else Icons.Filled.KeyboardArrowRight,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(18.dp),
        )
    }
}

/**
 * The suite rule for folds (Click-opened panels scroll fully on screen): put
 * this on what a fold reveals and, when it appears, the page scrolls until all
 * of it is on screen (or its top, if it is taller than the screen). The short
 * wait lets the fold lay out first.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.revealOnAppear(): Modifier {
    val requester = remember { BringIntoViewRequester() }
    LaunchedEffect(Unit) {
        delay(80)
        requester.bringIntoView()
    }
    return this.bringIntoViewRequester(requester)
}

/** The faint chevron at the end of a tappable row. */
@Composable
fun RowChevron() {
    Icon(
        Icons.Filled.KeyboardArrowRight,
        contentDescription = null,
        tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f),
        modifier = Modifier.size(20.dp),
    )
}

/**
 * A field filled in the page's grey with rounded corners and no underline: the
 * slicker stand-in for Material's outlined box, which read as a form.
 */
@Composable
fun FilledField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    @DrawableRes leading: Int? = null,
    keyboardType: KeyboardType = KeyboardType.Text,
    trailing: (@Composable () -> Unit)? = null,
) {
    val context = LocalContext.current
    val tv = remember { isTv(context) }
    val keyboard = LocalSoftwareKeyboardController.current
    var editing by remember { mutableStateOf(false) }
    LaunchedEffect(editing) {
        if (editing) keyboard?.show()
    }
    TextField(
        value = value,
        readOnly = tv && !editing,
        onValueChange = onValueChange,
        placeholder = { Text(placeholder) },
        singleLine = true,
        leadingIcon = leading?.let { { Icon(painterResource(it), contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant) } },
        trailingIcon = trailing,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
        shape = RoundedCornerShape(12.dp),
        colors = TextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.background,
            unfocusedContainerColor = MaterialTheme.colorScheme.background,
            disabledContainerColor = MaterialTheme.colorScheme.background,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
            disabledIndicatorColor = Color.Transparent,
        ),
        modifier = modifier
            .fillMaxWidth()
            .then(if (tv) Modifier.focusRing(12.dp).okToType(editing) { editing = it } else Modifier)
            .dpadCanLeave(),
    )
}

/** One row of a card in Tune this app: symbol, title (and a line under it), then a value or chevron. */
@Composable
fun TuneRow(
    title: String,
    @DrawableRes icon: Int? = null,
    subtitle: String? = null,
    value: String? = null,
    titleColor: Color = Color.Unspecified,
    chevron: Boolean = true,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (icon != null) IconTile(icon = icon, size = 32)
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge, color = titleColor)
            if (subtitle != null) {
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        if (value != null) {
            Text(value, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (chevron && onClick != null) RowChevron()
    }
}

/** A Tune row whose value is chosen from a short menu (Appearance, Language), as the iPhone's menu picker. */
@Composable
fun <T> TunePickerRow(
    title: String,
    @DrawableRes icon: Int,
    options: List<Pair<T, String>>,
    selected: T,
    onPick: (T) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box {
        TuneRow(
            title = title,
            icon = icon,
            value = options.firstOrNull { it.first == selected }?.second,
            onClick = { open = true },
        )
        // Anchored at the row's right end, under the value, as the iPhone's menu.
        Box(Modifier.align(Alignment.BottomEnd)) {
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                options.forEach { (key, label) ->
                    DropdownMenuItem(
                        text = { Text(label, fontWeight = if (key == selected) FontWeight.SemiBold else FontWeight.Normal) },
                        onClick = { open = false; onPick(key) },
                    )
                }
            }
        }
    }
}

/** The hairline between rows of one card, indented past the symbol as on iOS. */
@Composable
fun RowDivider(indent: Int = 58) {
    HorizontalDivider(
        modifier = Modifier.padding(start = indent.dp),
        thickness = 0.5.dp,
        color = MaterialTheme.colorScheme.outline.copy(alpha = 0.25f),
    )
}

/** Room between groups on a grouped page. */
@Composable
fun GroupGap() = Spacer(Modifier.width(1.dp).heightIn(min = 6.dp))

/**
 * The mode's symbol: a Material Symbol standing in for the iPhone's SF Symbol.
 * The symbols are vector files in res/drawable (sym_*.xml), not the extended
 * icon library, which would roughly double the app's size with no shrinking on.
 */
@DrawableRes
fun Mode.icon(): Int = when (this) {
    Mode.CLICKER -> R.drawable.sym_slideshow
    Mode.VIEWER -> R.drawable.sym_visibility
    Mode.FULL_CONTROL -> R.drawable.sym_mouse
    Mode.TRACKPAD -> R.drawable.sym_touch_app
    Mode.SECOND_SCREEN -> R.drawable.sym_screen_share
}
