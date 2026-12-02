package app.tether.schedules

import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.ListRow
import app.tether.design.components.TetherSearchField
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import java.time.ZoneId

private const val TIME_ZONE_LIMIT = 50

/** The sheet a row opens. Each choice writes its field, then the sheet closes. */
internal enum class SchedulePicker { Project, Model, TimeZone }

/** Shows the picker for [picker], if one is open. Every choice closes it again. */
@Composable
internal fun SchedulePickerSheet(
    picker: SchedulePicker?,
    state: ScheduleEditorState,
    model: ScheduleEditorViewModel,
    onClose: () -> Unit,
) {
    when (picker) {
        SchedulePicker.Project ->
            ChoiceSheet(
                title = stringResource(R.string.schedules_choose_project),
                choices = state.projects.map { it.id to it.name },
                onSelect = { id ->
                    model.edit { it.copy(projectId = id) }
                    onClose()
                },
                onDismiss = onClose,
            )
        SchedulePicker.Model ->
            ChoiceSheet(
                title = stringResource(R.string.schedules_choose_model),
                choices =
                    state.models.map {
                        modelKey(it) to
                            "${it.label} · ${it.provider}"
                    },
                onSelect = { choice ->
                    state.models.firstOrNull { modelKey(it) == choice }?.let { chosen ->
                        model.edit {
                            it.copy(
                                provider = chosen.provider,
                                modelId = chosen.modelId,
                            )
                        }
                    }
                    onClose()
                },
                onDismiss = onClose,
            )
        SchedulePicker.TimeZone ->
            TimeZoneSheet(
                current = state.form.timeZoneId,
                onSelect = { zone ->
                    model.edit { it.copy(timeZoneId = zone) }
                    onClose()
                },
                onDismiss = onClose,
            )
        null -> Unit
    }
}

private fun modelKey(choice: ScheduleModelChoice): String = "${choice.provider}|${choice.modelId}"

@Composable
private fun ChoiceSheet(
    title: String,
    choices: List<Pair<String, String>>,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = title, onDismiss = onDismiss) {
        LazyColumn(modifier = Modifier.heightIn(max = TetherSize.paneDetailMin)) {
            items(choices, key = { it.first }) { (id, label) ->
                ListRow(title = label, onClick = { onSelect(id) })
            }
        }
    }
}

@Composable
private fun TimeZoneSheet(
    current: String,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val zones =
        remember(query, current) {
            ZoneId
                .getAvailableZoneIds()
                .asSequence()
                .filter { query.isBlank() || it.contains(query.trim(), ignoreCase = true) }
                .sortedWith(compareBy<String> { it != current }.thenBy { it })
                .take(TIME_ZONE_LIMIT)
                .toList()
        }
    TetherSheet(title = stringResource(R.string.schedules_choose_timezone), onDismiss = onDismiss) {
        TetherSearchField(
            value = query,
            onValueChange = { query = it },
            placeholder = stringResource(R.string.schedules_timezone),
            clearLabel = stringResource(R.string.schedules_search_clear),
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        LazyColumn(modifier = Modifier.heightIn(max = TetherSize.paneDetailMin)) {
            items(
                zones,
                key = { it },
            ) { zone -> ListRow(title = zone, onClick = { onSelect(zone) }) }
        }
    }
}
