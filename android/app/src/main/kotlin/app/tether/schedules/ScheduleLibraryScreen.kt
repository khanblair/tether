package app.tether.schedules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.design.Clock
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherSearchField
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** The task library and ten starter templates. A template is copied as an off draft. */
@Composable
fun ScheduleLibraryScreen(
    gateway: ScheduleGateway,
    onBack: () -> Unit,
    onNewTask: () -> Unit,
    onOpenTask: (String) -> Unit,
) {
    val model: ScheduleLibraryViewModel =
        viewModel(factory = viewModelFactory { initializer { ScheduleLibraryViewModel(gateway) } })
    val state by model.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refresh() }
    val yoursLabel = stringResource(R.string.schedules_yours)
    val templatesLabel = stringResource(R.string.schedules_templates)
    var sortOpen by remember { mutableStateOf(false) }
    var preview by remember { mutableStateOf<ScheduleTemplate?>(null) }

    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.schedules_title),
                navigationIcon = { BackButton(onBack) },
                actions = {
                    TetherTextButton(
                        label = stringResource(R.string.schedules_sort),
                        onClick = { sortOpen = true },
                    )
                },
            )
        },
        bottomBar = {
            if (state.tab == ScheduleListTab.Yours) {
                PrimaryButton(
                    label = stringResource(R.string.schedules_new),
                    onClick = onNewTask,
                    modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
                )
            }
        },
    ) { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            SegmentedControl(
                options = ScheduleListTab.entries,
                selected = state.tab,
                onSelect = model::setTab,
                label = { tab -> if (tab == ScheduleListTab.Yours) yoursLabel else templatesLabel },
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
            TetherSearchField(
                value = state.query,
                onValueChange = model::setQuery,
                placeholder = stringResource(R.string.schedules_search),
                clearLabel = stringResource(R.string.schedules_search_clear),
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
            if (state.tab == ScheduleListTab.Yours) {
                ScheduleFilters(state.filter, model::setFilter)
            }
            LibraryFailure(state, model::refresh)
            LibraryBody(state, model, onOpenTask) { template -> preview = template }
        }
    }
    if (sortOpen) {
        SortSheet(
            onDismiss = { sortOpen = false },
            onPick = { sort ->
                model.setSort(sort)
                sortOpen = false
            },
        )
    }
    preview?.let { template ->
        TemplatePreviewSheet(
            template = template,
            onDismiss = { preview = null },
            onCreate = {
                preview = null
                model.createFromTemplate(template.id, onOpenTask)
            },
        )
    }
}

@Composable
private fun LibraryFailure(
    state: ScheduleLibraryState,
    onRetry: () -> Unit,
) {
    val failure = state.failure ?: return
    InlineBanner(
        text = stringResource(state.missingRequirement?.messageRes() ?: failure.messageRes()),
        tone = BannerTone.Danger,
        actionLabel = stringResource(R.string.schedules_retry),
        onAction = onRetry,
        modifier = Modifier.padding(horizontal = TetherSpace.space4),
    )
}

/** The spinner while loading, otherwise the list for the chosen tab. */
@Composable
private fun ColumnScope.LibraryBody(
    state: ScheduleLibraryState,
    model: ScheduleLibraryViewModel,
    onOpenTask: (String) -> Unit,
    onPreview: (ScheduleTemplate) -> Unit,
) {
    when {
        state.loading -> CircularProgressIndicator(modifier = Modifier.padding(TetherSpace.space4))
        state.tab == ScheduleListTab.Yours -> YoursList(state, onOpenTask, model::setEnabled)
        else -> TemplatesList(state, onPreview)
    }
}

/** The saved tasks after search, filter, and sort. */
@Composable
private fun ColumnScope.YoursList(
    state: ScheduleLibraryState,
    onOpenTask: (String) -> Unit,
    onEnabled: (String, Boolean) -> Unit,
) {
    val visible = visibleTasks(state)
    if (visible.isEmpty()) {
        EmptyScheduleList(
            filtered = state.query.isNotBlank() || state.filter != ScheduleListFilter.All,
        )
    } else {
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            contentPadding =
                androidx.compose.foundation.layout.PaddingValues(
                    TetherSpace.space4,
                ),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            items(visible, key = ScheduleTask::id) { task ->
                ScheduleTaskRow(
                    task = task,
                    busy = state.busyId == task.id,
                    onOpen = { onOpenTask(task.id) },
                    onEnabled = { onEnabled(task.id, it) },
                )
            }
        }
    }
}

/** The starter templates that match the search. Tapping one opens its preview. */
@Composable
private fun ColumnScope.TemplatesList(
    state: ScheduleLibraryState,
    onPreview: (ScheduleTemplate) -> Unit,
) {
    val templates = visibleTemplates(state)
    if (templates.isEmpty()) {
        Text(
            text = stringResource(R.string.schedules_templates_empty),
            color = TetherTheme.colors.text2,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(TetherSpace.space4),
        )
    } else {
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            contentPadding =
                androidx.compose.foundation.layout.PaddingValues(
                    TetherSpace.space4,
                ),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            items(templates, key = ScheduleTemplate::id) { template ->
                ListGroup {
                    ListRow(
                        title = template.title,
                        subtitle = template.description,
                        leading = {
                            app.tether.design.components.TetherIcon(
                                TetherIcons.Clock,
                                null,
                            )
                        },
                        onClick = { onPreview(template) },
                    )
                }
            }
        }
    }
}

private fun visibleTemplates(state: ScheduleLibraryState): List<ScheduleTemplate> =
    state.templates.filter { template ->
        state.query.isBlank() ||
            template.title.contains(state.query.trim(), ignoreCase = true) ||
            template.description.contains(state.query.trim(), ignoreCase = true)
    }

@Composable
private fun SortSheet(
    onDismiss: () -> Unit,
    onPick: (ScheduleListSort) -> Unit,
) {
    TetherSheet(
        title = stringResource(R.string.schedules_sort),
        onDismiss = onDismiss,
    ) {
        ScheduleListSort.entries.forEach { sort ->
            ListRow(
                title = stringResource(sort.labelRes()),
                onClick = { onPick(sort) },
            )
        }
    }
}

@Composable
private fun TemplatePreviewSheet(
    template: ScheduleTemplate,
    onDismiss: () -> Unit,
    onCreate: () -> Unit,
) {
    TetherSheet(
        title = stringResource(R.string.schedules_template_preview),
        onDismiss = onDismiss,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                template.title,
                style = MaterialTheme.typography.titleMedium,
                color = TetherTheme.colors.text,
            )
            Text(
                template.description,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
            Text(
                stringResource(
                    R.string.schedules_required_capability,
                    template.requiredCapability,
                ),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
            Text(
                stringResource(R.string.schedules_draft_off),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
            PrimaryButton(
                label = stringResource(R.string.schedules_create_draft),
                onClick = onCreate,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

private fun ScheduleListSort.labelRes(): Int =
    when (this) {
        ScheduleListSort.NextRun -> R.string.schedules_sort_next
        ScheduleListSort.Recent -> R.string.schedules_sort_recent
        ScheduleListSort.Title -> R.string.schedules_sort_title
    }

internal fun ScheduleRunStatus.labelRes(): Int =
    when (this) {
        ScheduleRunStatus.Queued -> R.string.schedules_status_queued
        ScheduleRunStatus.Running -> R.string.schedules_status_running
        ScheduleRunStatus.WaitingApproval -> R.string.schedules_status_waiting
        ScheduleRunStatus.Blocked -> R.string.schedules_status_blocked
        ScheduleRunStatus.Delayed -> R.string.schedules_status_delayed
        ScheduleRunStatus.Failed -> R.string.schedules_status_failed
        ScheduleRunStatus.Completed -> R.string.schedules_status_completed
        ScheduleRunStatus.Stopped -> R.string.schedules_status_stopped
        ScheduleRunStatus.Missed -> R.string.schedules_status_missed
    }

private fun ScheduleFailure.messageRes(): Int =
    when (this) {
        ScheduleFailure.Load -> R.string.schedules_load_failed
        ScheduleFailure.Action -> R.string.schedules_action_failed
        ScheduleFailure.Template -> R.string.schedules_template_failed
    }
