package app.tether.storage.resources

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.tokens.TetherSpace

/**
 * The "App resource use" card on the Storage screen. Numbers are read every
 * [RESOURCE_REFRESH_MS] while the screen is started, and on Refresh.
 */
@Composable
fun ResourceUsageCard(viewModel: ResourceUsageViewModel) {
    val lifecycleOwner = LocalLifecycleOwner.current
    LaunchedEffect(viewModel, lifecycleOwner) {
        lifecycleOwner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            viewModel.pollWhileVisible()
        }
    }
    val state by viewModel.state.collectAsStateWithLifecycle()
    val usage = state.usage.takeUnless { state.failed }
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        SectionTitle(text = stringResource(R.string.resource_section_title))
        ResourceRows(usage, state.cpuPercent)
        if (usage?.truncated == true) {
            Text(
                text = stringResource(R.string.resource_partial),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
        }
        if (state.failed) {
            InlineBanner(
                text = stringResource(R.string.resource_read_failed),
                tone = BannerTone.Danger,
            )
        }
        SecondaryButton(
            label = stringResource(R.string.resource_refresh),
            onClick = viewModel::refresh,
            enabled = !state.loading,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/**
 * One row per number. A null [usage] shows "Unavailable" on every row. [cpuPercent] is null until
 * two readings exist.
 */
@Composable
private fun ResourceRows(
    usage: AppResources?,
    cpuPercent: Int?,
) {
    ListGroup {
        ListRow(
            title = stringResource(R.string.resource_memory_now),
            trailing = { ValueText(bytesLabel(usage?.rssBytes)) },
        )
        ListRow(
            title = stringResource(R.string.resource_memory_peak),
            trailing = { ValueText(bytesLabel(usage?.peakRssBytes)) },
        )
        ListRow(
            title = stringResource(R.string.resource_cpu_use),
            trailing = { ValueText(cpuPercentLabel(usage, cpuPercent)) },
        )
        ListRow(
            title = stringResource(R.string.resource_cpu_time),
            trailing = { ValueText(cpuLabel(usage?.cpuTimeMs)) },
        )
        ListRow(
            title = stringResource(R.string.resource_threads),
            trailing = { ValueText(usage?.threadCount?.toString() ?: unavailable()) },
        )
        ListRow(
            title = stringResource(R.string.resource_data_folder),
            trailing = { ValueText(bytesLabel(usage?.dataBytes)) },
        )
        ListRow(
            title = stringResource(R.string.resource_cache_folder),
            trailing = { ValueText(bytesLabel(usage?.cacheBytes)) },
        )
        ListRow(
            title = stringResource(R.string.resource_database),
            trailing = { ValueText(bytesLabel(usage?.databaseBytes)) },
        )
    }
}

@Composable
private fun ValueText(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
}

@Composable
private fun unavailable(): String = stringResource(R.string.resource_unavailable)

@Composable
private fun bytesLabel(bytes: Long?): String =
    if (bytes == null) unavailable() else byteLabel(bytes)

@Composable
private fun cpuLabel(milliseconds: Long?): String {
    if (milliseconds == null) return unavailable()
    val time = cpuTimeOf(milliseconds)
    return if (time.minutes == 0L) {
        stringResource(R.string.resource_cpu_seconds, time.seconds)
    } else {
        stringResource(R.string.resource_cpu_minutes, time.minutes, time.seconds)
    }
}

@Composable
private fun cpuPercentLabel(
    usage: AppResources?,
    percent: Int?,
): String =
    when {
        usage?.cpuTimeMs == null -> unavailable()
        percent == null -> stringResource(R.string.resource_measuring)
        else -> stringResource(R.string.resource_cpu_percent, percent)
    }
