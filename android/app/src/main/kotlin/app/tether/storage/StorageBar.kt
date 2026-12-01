package app.tether.storage

import android.text.format.Formatter
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherColors
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace

/** A part smaller than this share of the total, in percent, merges into "Other". */
private const val MERGE_BELOW_PERCENT = 2L
private const val PERCENT = 100L

/**
 * The bar parts for [rows]: zero rows dropped, the largest first, and every part under 2% of the
 * total merged into one "Other" part, which comes last. An all-zero total gives no parts.
 */
fun barSegments(rows: List<StorageRow>): List<BarSegment> {
    val present = rows.filter { it.bytes > 0L }.sortedByDescending { it.bytes }
    val total = present.sumOf { it.bytes }
    if (total <= 0L) return emptyList()
    val (small, large) =
        present.partition { it.bytes * PERCENT < total * MERGE_BELOW_PERCENT }
    val parts = large.map { BarSegment(it.category, it.bytes) }
    val other = small.sumOf { it.bytes }
    return if (other > 0L) parts + BarSegment(null, other) else parts
}

/** The neutral steps used for the parts, in order. Accent colors never appear here. */
internal fun segmentColor(
    index: Int,
    colors: TetherColors,
): Color {
    val ramp =
        listOf(colors.text2, colors.text3, colors.lineInput, colors.textDisabled, colors.line)
    return ramp[index % ramp.size]
}

/**
 * A stacked bar of the parts, sized by their bytes. The screen lists the same parts as text in
 * [StorageLegend], so color is never the only signal. The description lists each part and size.
 */
@Composable
fun StorageBar(
    segments: List<BarSegment>,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val colors = TetherTheme.colors
    val parts =
        segments.map { segment ->
            stringResource(
                R.string.storage_bar_part,
                storageCategoryName(segment.category),
                Formatter.formatShortFileSize(context, segment.bytes),
            )
        }
    val description = parts.joinToString(separator = ", ")
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .height(TetherSpace.space3)
                .clip(RoundedCornerShape(TetherRadius.full))
                .background(colors.surfaceSunken)
                .semantics { contentDescription = description },
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space0_5),
    ) {
        segments.forEachIndexed { index, segment ->
            Box(
                modifier =
                    Modifier
                        .weight(segment.bytes.toFloat())
                        .fillMaxHeight()
                        .background(segmentColor(index, colors)),
            )
        }
    }
}

/** The text list under the bar: a swatch, the name, and the size of each part. */
@Composable
fun StorageLegend(
    segments: List<BarSegment>,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val colors = TetherTheme.colors
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        segments.forEachIndexed { index, segment ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier =
                        Modifier
                            .size(TetherSpace.space2)
                            .background(
                                segmentColor(index, colors),
                                RoundedCornerShape(TetherRadius.xs),
                            ),
                )
                Spacer(Modifier.width(TetherSpace.space2))
                Text(
                    text = storageCategoryName(segment.category),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.text,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = Formatter.formatShortFileSize(context, segment.bytes),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.text2,
                )
            }
        }
    }
}

/** The name of a bar part. A null category is the merged "Other" part. */
@Composable
internal fun storageCategoryName(category: StorageCategory?): String =
    stringResource(
        when (category) {
            null -> R.string.storage_bar_other
            StorageCategory.Projects -> R.string.storage_category_projects
            StorageCategory.Sessions -> R.string.storage_category_sessions
            StorageCategory.MemoryVaultSkills -> R.string.storage_category_memory
            StorageCategory.LinuxMode -> R.string.storage_category_linux
            StorageCategory.SandboxPacks -> R.string.storage_category_runtimes
            StorageCategory.Caches -> R.string.storage_category_caches
            StorageCategory.RewindData -> R.string.storage_category_rewind
            StorageCategory.Keys -> R.string.storage_category_keys
        },
    )
