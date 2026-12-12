package app.tether.schedules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.DangerButton
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

private val dayLabels =
    intArrayOf(
        R.string.schedules_monday,
        R.string.schedules_tuesday,
        R.string.schedules_wednesday,
        R.string.schedules_thursday,
        R.string.schedules_friday,
        R.string.schedules_saturday,
        R.string.schedules_sunday,
    )

/** Task settings, its latest run, and durable history with links to related sessions. */
@Composable
fun ScheduleDetailScreen(
    gateway: ScheduleGateway,
    taskId: String,
    onBack: () -> Unit,
    onEdit: () -> Unit,
    onOpenSession: (String) -> Unit,
    onDeleted: () -> Unit,
) {
    val model: ScheduleDetailViewModel =
        viewModel(
            key = taskId,
            factory = viewModelFactory { initializer { ScheduleDetailViewModel(gateway, taskId) } },
        )
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refresh() }
    var confirmDelete by remember { mutableStateOf(false) }
    val task = state.task
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = task?.draft?.title ?: stringResource(R.string.schedules_detail),
                navigationIcon = { BackButton(onBack) },
                actions = {
                    TetherTextButton(
                        label = stringResource(R.string.schedules_edit),
                        onClick = onEdit,
                    )
                },
            )
        },
        bottomBar = {
            if (task != null) {
                RunOrStopButton(
                    running = task.runningRunId != null,
                    busy = state.busy,
                    onStop = model::stop,
                    onRunNow = model::runNow,
                )
            }
        },
    ) { padding ->
        when {
            state.loading ->
                CircularProgressIndicator(
                    modifier = Modifier.padding(padding).padding(TetherSpace.space4),
                )
            task == null ->
                InlineBanner(
                    text = stringResource(R.string.schedules_load_failed),
                    tone = BannerTone.Danger,
                    actionLabel = stringResource(R.string.schedules_retry),
                    onAction = model::refresh,
                    modifier = Modifier.padding(padding).padding(TetherSpace.space4),
                )
            else ->
                DetailList(
                    task = task,
                    state = state,
                    model = model,
                    padding = padding,
                    onOpenSession = onOpenSession,
                    onEdit = onEdit,
                    onDelete = { confirmDelete = true },
                )
        }
    }
    if (confirmDelete && task != null) {
        DeleteSheet(
            title = stringResource(R.string.schedules_delete_confirm, task.draft.title),
            onDismiss = { confirmDelete = false },
            onConfirm = {
                confirmDelete = false
                model.delete(onDeleted)
            },
        )
    }
}

@Composable
private fun RunOrStopButton(
    running: Boolean,
    busy: Boolean,
    onStop: () -> Unit,
    onRunNow: () -> Unit,
) {
    if (running) {
        DangerButton(
            label = stringResource(R.string.schedules_stop),
            onClick = onStop,
            enabled = !busy,
            modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
        )
    } else {
        PrimaryButton(
            label = stringResource(R.string.schedules_run_now),
            onClick = onRunNow,
            loading = busy,
            modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
        )
    }
}

@Composable
private fun DetailList(
    task: ScheduleTask,
    state: ScheduleDetailState,
    model: ScheduleDetailViewModel,
    padding: PaddingValues,
    onOpenSession: (String) -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(padding),
        contentPadding =
            PaddingValues(
                TetherSpace.space4,
            ),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        state.failure?.let { failure ->
            item {
                val editFixes = state.missingRequirement?.fixedInEditor() == true
                InlineBanner(
                    text =
                        stringResource(
                            state.missingRequirement?.messageRes()
                                ?: failure.messageRes(),
                        ),
                    tone = BannerTone.Danger,
                    actionLabel =
                        stringResource(
                            if (editFixes) R.string.schedules_edit else R.string.schedules_retry,
                        ),
                    onAction = if (editFixes) onEdit else model::refresh,
                )
            }
        }
        item {
            TaskSummary(
                task = task,
                busy = state.busy,
                onToggle = model::setEnabled,
            )
        }
        item { SectionTitle(text = stringResource(R.string.schedules_prompt)) }
        item {
            Text(
                text = task.draft.prompt,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
                modifier =
                    Modifier.fillMaxWidth().padding(
                        horizontal = TetherSpace.space4,
                    ),
            )
        }
        historyItems(state.history, onOpenSession)
        item {
            DangerButton(
                label = stringResource(R.string.schedules_delete),
                onClick = onDelete,
                icon = TetherIcons.Trash2,
                modifier = Modifier.fillMaxWidth().padding(top = TetherSpace.space4),
            )
        }
    }
}

@Composable
private fun TaskSummary(
    task: ScheduleTask,
    busy: Boolean,
    onToggle: (Boolean) -> Unit,
) {
    val switchLabel =
        stringResource(if (task.enabled) R.string.schedules_disable else R.string.schedules_enable)
    ListGroup {
        ListRow(
            title =
                stringResource(if (task.enabled) R.string.schedules_on else R.string.schedules_off),
            subtitle =
                task.nextRunAtMillis?.let {
                    stringResource(
                        R.string.schedules_next_at,
                        dateText(it),
                    )
                },
            trailing = {
                Switch(
                    checked = task.enabled,
                    onCheckedChange = onToggle,
                    enabled = !busy,
                    modifier =
                        Modifier.semantics {
                            contentDescription = switchLabel
                        },
                )
            },
        )
        ListRow(
            title = stringResource(R.string.schedules_project),
            subtitle =
                task.draft.projectId.ifBlank { stringResource(R.string.schedules_no_project) },
        )
        ListRow(
            title = stringResource(R.string.schedules_model),
            subtitle = "${task.draft.provider} · ${task.draft.modelId}",
        )
        ListRow(
            title = stringResource(R.string.schedules_recurrence),
            subtitle = recurrenceText(task.draft),
        )
        ListRow(
            title = stringResource(R.string.schedules_permission),
            subtitle = stringResource(task.draft.permissionMode.labelRes()),
        )
    }
}

private fun LazyListScope.historyItems(
    history: List<ScheduleRun>,
    onOpenSession: (String) -> Unit,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_history)) }
    if (history.isEmpty()) {
        item {
            Text(
                stringResource(R.string.schedules_history_empty),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
        }
    } else {
        items(history, key = ScheduleRun::id) { run ->
            ScheduleRunRow(run, onOpenSession)
        }
    }
}

@Composable
private fun DeleteSheet(
    title: String,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    TetherSheet(title = title, onDismiss = onDismiss) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.schedules_delete_body),
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
                TetherTextButton(
                    label = stringResource(R.string.schedules_cancel),
                    onClick = onDismiss,
                    modifier = Modifier.weight(1f),
                )
                DangerButton(
                    label = stringResource(R.string.schedules_delete),
                    onClick = onConfirm,
                    filled = true,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@Composable
private fun recurrenceText(draft: ScheduleDraft): String {
    val pattern =
        if (draft.recurrence.frequency == ScheduleFrequency.Daily) {
            stringResource(R.string.schedules_daily)
        } else {
            stringResource(R.string.schedules_weekly) + " · " +
                stringResource(dayRes(draft.recurrence.dayOfWeek ?: 1))
        }
    return "$pattern · ${draft.recurrence.hour.toString().padStart(
        2,
        '0',
    )}:${draft.recurrence.minute.toString().padStart(2, '0')} · ${draft.timeZoneId}"
}

/** Monday is day 1. Any value outside 1 to 7 reads as Sunday, as it always has. */
private fun dayRes(day: Int): Int = dayLabels.getOrElse(day - 1) { dayLabels.last() }

private fun ScheduleDetailFailure.messageRes(): Int =
    when (this) {
        ScheduleDetailFailure.Load -> R.string.schedules_load_failed
        ScheduleDetailFailure.Action -> R.string.schedules_action_failed
        ScheduleDetailFailure.Run -> R.string.schedules_run_failed
        ScheduleDetailFailure.Delete -> R.string.schedules_action_failed
    }
