package app.tether.schedules

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherSpace
import app.tether.session.nameRes

private const val WEEKDAY_COUNT = 7

/** The failure banner, and the warnings when the choices are empty. */
internal fun LazyListScope.editorBanners(
    state: ScheduleEditorState,
    onRetry: () -> Unit,
) {
    state.failure?.let { failure ->
        item { EditorFailureBanner(failure, onRetry) }
    }
    if (state.projects.isEmpty() && state.form.templateId != null) {
        item {
            InlineBanner(
                text = stringResource(R.string.schedules_no_projects),
                tone = BannerTone.Warning,
            )
        }
    }
    if (state.models.isEmpty()) {
        item {
            InlineBanner(
                text = stringResource(R.string.schedules_no_models),
                tone = BannerTone.Warning,
            )
        }
    }
}

@Composable
private fun EditorFailureBanner(
    failure: ScheduleEditorFailure,
    onRetry: () -> Unit,
) {
    val canRetry = failure == ScheduleEditorFailure.Load
    InlineBanner(
        text = stringResource(failure.messageRes()),
        tone = BannerTone.Danger,
        actionLabel = if (canRetry) stringResource(R.string.schedules_retry) else null,
        onAction = if (canRetry) onRetry else null,
    )
}

/** The off-by-default note, the task title, and the prompt. */
internal fun LazyListScope.nameAndPromptItems(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
) {
    item {
        Text(
            stringResource(R.string.schedules_draft_off),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
    item {
        TetherTextField(
            value = form.title,
            onValueChange = { title -> model.edit { it.copy(title = title) } },
            label = { Text(stringResource(R.string.schedules_task_title)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    item {
        TetherTextField(
            value = form.prompt,
            onValueChange = { prompt -> model.edit { it.copy(prompt = prompt) } },
            label = { Text(stringResource(R.string.schedules_prompt)) },
            minLines = 4,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** The project and model rows. Each one opens its picker sheet. */
internal fun LazyListScope.projectAndModelItems(
    state: ScheduleEditorState,
    form: ScheduleForm,
    onPickProject: () -> Unit,
    onPickModel: () -> Unit,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_project)) }
    item { ProjectRow(state.projects.firstOrNull { it.id == form.projectId }, form, onPickProject) }
    item { SectionTitle(text = stringResource(R.string.schedules_model)) }
    item { ModelRow(state, form, onPickModel) }
}

/**
 * The project row. A task with no project runs as a chat, with no project files or shell, and the
 * row says so. A task from a template needs a project, so it asks for one instead.
 */
@Composable
private fun ProjectRow(
    chosen: ScheduleProjectChoice?,
    form: ScheduleForm,
    onClick: () -> Unit,
) {
    val optional = form.projectId.isBlank() && form.templateId == null
    ListGroup {
        ListRow(
            title =
                when {
                    chosen != null -> chosen.name
                    optional -> stringResource(R.string.schedules_no_project)
                    else -> stringResource(R.string.schedules_choose_project)
                },
            subtitle = if (optional) stringResource(R.string.schedules_no_project_body) else null,
            onClick = onClick,
        )
    }
}

/** The model row names the model and its provider, as the shared model sheet does. */
@Composable
private fun ModelRow(
    state: ScheduleEditorState,
    form: ScheduleForm,
    onClick: () -> Unit,
) {
    val chosen = state.models.findModel(form)
    ListGroup {
        ListRow(
            title = chosen?.second?.displayName ?: stringResource(R.string.schedules_choose_model),
            subtitle = chosen?.first?.let { stringResource(it.nameRes()) },
            onClick = onClick,
        )
    }
}

/** Daily or weekly, and the weekday chips when the task runs weekly. */
internal fun LazyListScope.recurrenceItems(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
    dailyLabel: String,
    weeklyLabel: String,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_recurrence)) }
    item {
        SegmentedControl(
            options = ScheduleFrequency.entries,
            selected = form.frequency,
            onSelect = { frequency -> model.edit { it.copy(frequency = frequency) } },
            label = { frequency ->
                if (frequency ==
                    ScheduleFrequency.Daily
                ) {
                    dailyLabel
                } else {
                    weeklyLabel
                }
            },
        )
    }
    if (form.frequency == ScheduleFrequency.Weekly) {
        item { WeekdayChips(form, model) }
    }
}

@Composable
private fun WeekdayChips(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
) {
    Row(
        modifier =
            Modifier.fillMaxWidth().horizontalScroll(
                rememberScrollState(),
            ),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        for (day in 1..WEEKDAY_COUNT) {
            TetherChip(
                label = stringResource(dayRes(day)),
                tone =
                    if (form.dayOfWeek ==
                        day
                    ) {
                        ChipTone.Accent
                    } else {
                        ChipTone.Neutral
                    },
                leadingIcon =
                    if (form.dayOfWeek == day) TetherIcons.CircleCheck else null,
                onClick = { model.edit { it.copy(dayOfWeek = day) } },
            )
        }
    }
}

/** The hour and minute fields, typed as numbers. */
internal fun LazyListScope.timeItems(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_time)) }
    item {
        Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
            TetherTextField(
                value = form.hour,
                onValueChange = { hour -> model.edit { it.copy(hour = hour) } },
                label = { Text(stringResource(R.string.schedules_hour)) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            TetherTextField(
                value = form.minute,
                onValueChange = { minute -> model.edit { it.copy(minute = minute) } },
                label = { Text(stringResource(R.string.schedules_minute)) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

/** The time zone row. It opens the zone search sheet. */
internal fun LazyListScope.timeZoneItems(
    form: ScheduleForm,
    onPickTimeZone: () -> Unit,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_timezone)) }
    item {
        ListGroup {
            ListRow(title = form.timeZoneId, onClick = onPickTimeZone)
        }
    }
}

/** Permission mode as a radio group. */
internal fun LazyListScope.permissionItems(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
) {
    item { SectionTitle(text = stringResource(R.string.schedules_permission)) }
    item {
        ListGroup(modifier = Modifier.selectableGroup()) {
            SchedulePermission.entries.forEach { permission ->
                ListRow(
                    title = stringResource(permission.labelRes()),
                    subtitle = permission.descriptionRes()?.let { stringResource(it) },
                    trailing = {
                        RadioButton(
                            selected =
                                form.permissionMode == permission,
                            onClick = null,
                        )
                    },
                    modifier =
                        Modifier.selectable(
                            selected = form.permissionMode == permission,
                            role = Role.RadioButton,
                            onClick = {
                                model.edit {
                                    it.copy(
                                        permissionMode = permission,
                                    )
                                }
                            },
                        ),
                )
            }
        }
    }
}

/** The network switch and the optional spend limit, with the charging note. */
internal fun LazyListScope.limitItems(
    form: ScheduleForm,
    model: ScheduleEditorViewModel,
) {
    item {
        ListGroup {
            ListRow(
                title = stringResource(R.string.schedules_network),
                subtitle = stringResource(R.string.schedules_network_body),
                trailing = {
                    Switch(
                        checked = form.requiresNetwork,
                        onCheckedChange = null,
                    )
                },
                modifier =
                    Modifier.toggleable(
                        value = form.requiresNetwork,
                        role = Role.Switch,
                        onValueChange = { network ->
                            model.edit { it.copy(requiresNetwork = network) }
                        },
                    ),
            )
        }
    }
    item {
        TetherTextField(
            value = form.maxSpendMinor,
            onValueChange = { spend -> model.edit { it.copy(maxSpendMinor = spend) } },
            label = { Text(stringResource(R.string.schedules_spend_limit)) },
            supportingText = { Text(stringResource(R.string.schedules_spend_hint)) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    item {
        Text(
            stringResource(R.string.schedules_not_charging),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}

private fun ScheduleEditorFailure.messageRes(): Int =
    when (this) {
        ScheduleEditorFailure.Load -> R.string.schedules_load_failed
        ScheduleEditorFailure.Validation -> R.string.schedules_validation
        ScheduleEditorFailure.TimeZone -> R.string.schedules_invalid_timezone
        ScheduleEditorFailure.Save -> R.string.schedules_action_failed
    }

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

/** Monday is day 1. Any value outside 1 to 7 reads as Sunday, as it always has. */
private fun dayRes(day: Int): Int = dayLabels.getOrElse(day - 1) { dayLabels.last() }
