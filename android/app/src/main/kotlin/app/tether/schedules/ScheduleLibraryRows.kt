package app.tether.schedules

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ChipTone
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace
import app.tether.greeting.GreetingKind
import app.tether.greeting.ListGreeting
import java.text.DateFormat
import java.util.Date

@Composable
internal fun ScheduleFilters(
    selected: ScheduleListFilter,
    onSelect: (ScheduleListFilter) -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .horizontalScroll(
                    rememberScrollState(),
                ).padding(horizontal = TetherSpace.space4),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        ScheduleListFilter.entries.forEach { filter ->
            TetherChip(
                label = stringResource(filter.labelRes()),
                tone = if (filter == selected) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (filter == selected) TetherIcons.CircleCheck else null,
                onClick = { onSelect(filter) },
            )
        }
    }
}

@Composable
internal fun ScheduleTaskRow(
    task: ScheduleTask,
    busy: Boolean,
    onOpen: () -> Unit,
    onEnabled: (Boolean) -> Unit,
) {
    val status =
        task.lastStatus?.let { stringResource(it.labelRes()) }
            ?: stringResource(R.string.schedules_never_run)
    val next = task.nextRunAtMillis?.let(::dateText)
    val enabledLabel =
        stringResource(if (task.enabled) R.string.schedules_disable else R.string.schedules_enable)
    ListGroup {
        ListRow(
            title = task.draft.title,
            subtitle =
                if (next != null) {
                    stringResource(R.string.schedules_next_at, next)
                } else {
                    stringResource(R.string.schedules_off)
                },
            onClick = onOpen,
            trailing = {
                Switch(
                    checked = task.enabled,
                    onCheckedChange = onEnabled,
                    enabled = !busy,
                    modifier = Modifier.semantics { contentDescription = enabledLabel },
                )
            },
        )
        Text(
            text = stringResource(R.string.schedules_last_status, status),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
            modifier =
                Modifier.padding(
                    start = TetherSpace.space4,
                    end = TetherSpace.space4,
                    bottom = TetherSpace.space3,
                ),
        )
    }
}

@Composable
internal fun EmptyScheduleList(filtered: Boolean) {
    if (!filtered) {
        ListGreeting(
            kind = GreetingKind.ListTasks,
            modifier = Modifier.padding(vertical = TetherSpace.space6),
            body = stringResource(R.string.schedules_empty_body),
        )
        return
    }
    Column(
        modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        Text(
            text = stringResource(R.string.schedules_no_results),
            style = MaterialTheme.typography.titleMedium,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.schedules_no_results_body),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
}

internal fun dateText(timestamp: Long): String =
    DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(timestamp))

internal fun ScheduleListFilter.labelRes(): Int =
    when (this) {
        ScheduleListFilter.All -> R.string.schedules_filter_all
        ScheduleListFilter.Enabled -> R.string.schedules_filter_enabled
        ScheduleListFilter.NeedsAttention -> R.string.schedules_filter_attention
        ScheduleListFilter.Disabled -> R.string.schedules_filter_disabled
    }
