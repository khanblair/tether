package app.tether.artifacts

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** Table view: visible columns, sort, and an editable grid of the rows that are shown. */
@Composable
internal fun DataTable(
    content: DataContent,
    visible: DataContent,
    filtered: Boolean,
    onChange: (ArtifactContent) -> Unit,
) {
    val shownColumns = content.table.visibleColumns.ifEmpty { content.columns }
    val shownIndexes = content.columns.indices.filter { content.columns[it] in shownColumns }
    val sourceRows = if (filtered) visible.rows else content.rows
    val indexedRows = sortedRows(content, sourceRows)
    if (visible.rows.isEmpty()) {
        Text(
            stringResource(R.string.artifacts_editor_empty_data),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
    if (visible.rows.size > QUERY_LIMIT) {
        InlineBanner(
            text =
                pluralStringResource(
                    R.plurals.artifacts_editor_large_data,
                    QUERY_LIMIT,
                    QUERY_LIMIT,
                ),
            tone = BannerTone.Info,
        )
    }
    Text(
        stringResource(R.string.artifacts_editor_visible_columns),
        style = MaterialTheme.typography.labelMedium,
        color = TetherTheme.colors.text2,
        modifier = Modifier.semantics { heading() },
    )
    DataColumnChips(content, shownColumns, onChange)
    Text(
        stringResource(R.string.artifacts_editor_sort_by),
        style = MaterialTheme.typography.labelMedium,
        color = TetherTheme.colors.text2,
        modifier = Modifier.semantics { heading() },
    )
    DataSortControls(content, onChange)
    DataGrid(content, filtered, shownIndexes, indexedRows, onChange)
    if (!filtered) {
        DataRecordButtons(content, onChange)
    }
}

@Composable
private fun DataColumnChips(
    content: DataContent,
    shownColumns: List<String>,
    onChange: (ArtifactContent) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        content.columns.forEach { name ->
            TetherChip(
                label = name,
                tone = if (name in shownColumns) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = selectedColumnIcon(name in shownColumns),
                onClick = {
                    val next =
                        if (name in shownColumns) shownColumns - name else shownColumns + name
                    if (next.isNotEmpty()) {
                        onChange(
                            content.copy(table = content.table.copy(visibleColumns = next)),
                        )
                    }
                },
            )
        }
    }
}

private fun selectedColumnIcon(selected: Boolean): ImageVector? =
    if (selected) TetherIcons.CircleCheck else null

@Composable
private fun DataSortControls(
    content: DataContent,
    onChange: (ArtifactContent) -> Unit,
) {
    val directionLabel =
        if (content.table.descending) {
            R.string.artifacts_editor_sort_descending
        } else {
            R.string.artifacts_editor_sort_ascending
        }
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        content.columns.forEach { name ->
            TetherChip(
                label = name,
                tone = if (content.table.sortColumn == name) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon =
                    if (content.table.sortColumn == name) TetherIcons.CircleCheck else null,
                onClick = { onChange(content.copy(table = content.table.copy(sortColumn = name))) },
            )
        }
        TetherTextButton(
            label = stringResource(directionLabel),
            onClick = {
                onChange(
                    content.copy(
                        table = content.table.copy(descending = !content.table.descending),
                    ),
                )
            },
        )
    }
}

@Composable
private fun DataGrid(
    content: DataContent,
    filtered: Boolean,
    shownIndexes: List<Int>,
    rows: List<IndexedValue<List<DataValue>>>,
    onChange: (ArtifactContent) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
        Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
            shownIndexes.forEach { column ->
                ArtifactTextField(
                    value = content.columns[column],
                    onValueChange = { updated ->
                        onChange(content.renameColumn(column, updated))
                    },
                    label = stringResource(R.string.artifacts_editor_column_name, column + 1),
                    modifier =
                        Modifier
                            .width(
                                TetherSize.topBar * 2,
                            ).padding(vertical = TetherSpace.space1),
                )
            }
        }
        rows.take(QUERY_LIMIT).forEach { (row, values) ->
            Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
                shownIndexes.forEach { column ->
                    ArtifactTextField(
                        value = values[column].text,
                        onValueChange = { input ->
                            if (!filtered) {
                                onChange(content.withCellValue(row, values, column, input))
                            }
                        },
                        label = content.columns[column],
                        modifier =
                            Modifier
                                .width(
                                    TetherSize.topBar * 2,
                                ).padding(vertical = TetherSpace.space1),
                        keyboardType = KeyboardType.Text,
                        enabled = !filtered,
                    )
                }
            }
        }
    }
}

@Composable
private fun DataRecordButtons(
    content: DataContent,
    onChange: (ArtifactContent) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_record),
            onClick = {
                onChange(
                    content.copy(
                        rows =
                            content.rows +
                                listOf(
                                    List(content.columns.size) { DataValue(DataType.Null, "") },
                                ),
                    ),
                )
            },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_column),
            onClick = {
                onChange(
                    content.copy(
                        columns = content.columns + "",
                        rows = content.rows.map { it + DataValue(DataType.Null, "") },
                    ),
                )
            },
        )
    }
}

/** Rows with their original index, sorted by the sort column when one is set. */
private fun sortedRows(
    content: DataContent,
    sourceRows: List<List<DataValue>>,
): List<IndexedValue<List<DataValue>>> {
    val rows = sourceRows.withIndex().toList()
    val sortIndex = content.table.sortColumn?.let(content.columns::indexOf) ?: -1
    if (sortIndex < 0) return rows
    return rows.sortedWith { left, right ->
        compareCells(left.value, right.value, sortIndex, content.table.descending)
    }
}

/** Numbers compare as numbers when both cells are numeric. Other text compares ignoring case. */
private fun compareCells(
    left: List<DataValue>,
    right: List<DataValue>,
    sortIndex: Int,
    descending: Boolean,
): Int {
    val a = left.getOrNull(sortIndex)?.text.orEmpty()
    val b = right.getOrNull(sortIndex)?.text.orEmpty()
    val comparison =
        if (a.toDoubleOrNull() != null && b.toDoubleOrNull() != null) {
            a.toDouble().compareTo(b.toDouble())
        } else {
            a.compareTo(b, ignoreCase = true)
        }
    return if (descending) -comparison else comparison
}

private fun DataContent.renameColumn(
    index: Int,
    updated: String,
): DataContent {
    val old = columns[index]
    return copy(
        columns = columns.toMutableList().apply { set(index, updated) },
        table =
            table.copy(
                visibleColumns = table.visibleColumns.map { if (it == old) updated else it },
                sortColumn = if (table.sortColumn == old) updated else table.sortColumn,
            ),
        chart =
            chart?.copy(
                x = if (chart.x == old) updated else chart.x,
                y = if (chart.y == old) updated else chart.y,
            ),
    )
}

/** Replaces one cell. [values] is the stored row at [row], so the other cells stay as they are. */
private fun DataContent.withCellValue(
    row: Int,
    values: List<DataValue>,
    column: Int,
    input: String,
): DataContent =
    copy(
        rows =
            rows.toMutableList().apply {
                set(
                    row,
                    values.toMutableList().apply {
                        set(column, inferValue(input))
                    },
                )
            },
    )

private fun inferValue(input: String): DataValue =
    when {
        input.isBlank() -> DataValue(DataType.Null, "")
        input.equals(
            "true",
            true,
        ) ||
            input.equals("false", true) -> DataValue(DataType.Boolean, input.lowercase())
        input.toDoubleOrNull() != null -> DataValue(DataType.Number, input)
        else -> DataValue(DataType.Text, input)
    }
