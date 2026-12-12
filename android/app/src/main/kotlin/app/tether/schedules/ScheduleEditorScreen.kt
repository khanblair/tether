package app.tether.schedules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Scaffold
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
import app.tether.design.TetherTheme
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** Create or edit the task definition. Saving a new task keeps it off. */
@Composable
fun ScheduleEditorScreen(
    gateway: ScheduleGateway,
    taskId: String?,
    onBack: () -> Unit,
    onSaved: (String) -> Unit,
    onOpenProviders: () -> Unit,
) {
    val model: ScheduleEditorViewModel =
        viewModel(
            key = taskId ?: "new-schedule",
            factory = viewModelFactory { initializer { ScheduleEditorViewModel(gateway, taskId) } },
        )
    val state by model.state.collectAsStateWithLifecycle()
    val dailyLabel = stringResource(R.string.schedules_daily)
    val weeklyLabel = stringResource(R.string.schedules_weekly)
    var picker by remember { mutableStateOf<SchedulePicker?>(null) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { model.refreshChoices() }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title =
                    stringResource(
                        if (taskId == null) R.string.schedules_new else R.string.schedules_edit,
                    ),
                navigationIcon = { BackButton(onBack) },
            )
        },
        bottomBar = {
            PrimaryButton(
                label =
                    stringResource(
                        if (taskId == null) R.string.schedules_create else R.string.schedules_save,
                    ),
                onClick = { model.save(onSaved) },
                loading = state.saving,
                modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
            )
        },
    ) { padding ->
        if (state.loading) {
            CircularProgressIndicator(
                modifier = Modifier.padding(padding).padding(TetherSpace.space4),
            )
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(padding),
                contentPadding = PaddingValues(TetherSpace.space4),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                editorBanners(state, onRetry = model::load)
                nameAndPromptItems(state.form, model)
                projectAndModelItems(
                    state = state,
                    form = state.form,
                    onPickProject = { picker = SchedulePicker.Project },
                    onPickModel = { picker = SchedulePicker.Model },
                )
                recurrenceItems(state.form, model, dailyLabel, weeklyLabel)
                timeItems(state.form, model)
                timeZoneItems(state.form) { picker = SchedulePicker.TimeZone }
                permissionItems(state.form, model)
                limitItems(state.form, model)
            }
        }
    }
    SchedulePickerSheet(
        picker = picker,
        state = state,
        model = model,
        onOpenProviders = {
            picker = null
            onOpenProviders()
        },
        onClose = { picker = null },
    )
}
