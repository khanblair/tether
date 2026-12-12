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
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ChipTone
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** The sort row and the cell rows. A formula shows its saved value under the row when clean. */
@Composable
internal fun SheetGrid(
    scope: SheetScope,
    evaluated: List<List<String>>?,
    dirty: Boolean,
    cursor: CellCursor,
    onCursor: (CellCursor) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
        Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
            repeat(scope.width) { column ->
                TetherTextButton(
                    label =
                        stringResource(
                            R.string.artifacts_editor_sort_column,
                            columnName(column),
                        ),
                    onClick = { scope.update(scope.sheet.sortedByColumn(column)) },
                )
            }
        }
        scope.sheet.rows.indices.forEach { row ->
            GridRow(scope, row, cursor, onCursor)
            if (!dirty && evaluated != null && scope.sheet.formulas.isNotEmpty()) {
                Text(
                    text = evaluated.getOrNull(row)?.joinToString(" · ").orEmpty(),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
        }
    }
}

@Composable
private fun GridRow(
    scope: SheetScope,
    row: Int,
    cursor: CellCursor,
    onCursor: (CellCursor) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        repeat(scope.width) { column ->
            GridCell(
                scope = scope,
                row = row,
                column = column,
                selected = cursor.row == row && cursor.column == column,
                onSelect = { onCursor(CellCursor(row, column)) },
            )
        }
    }
}

@Composable
private fun GridCell(
    scope: SheetScope,
    row: Int,
    column: Int,
    selected: Boolean,
    onSelect: () -> Unit,
) {
    val address = "${columnName(column)}${row + 1}"
    val formula = scope.sheet.formulas.firstOrNull { it.cell.equals(address, ignoreCase = true) }
    val cells = scope.sheet.rows[row]
    val cellText = cells.getOrNull(column).orEmpty()
    Column(modifier = Modifier.width(TetherSize.topBar * 2)) {
        TetherChip(
            label = address,
            tone = if (selected) ChipTone.Accent else ChipTone.Neutral,
            leadingIcon = if (selected) TetherIcons.CircleCheck else null,
            onClick = onSelect,
        )
        ArtifactTextField(
            value = formula?.expression?.let { "=$it" } ?: cellText,
            onValueChange = { input ->
                scope.update(scope.sheet.updateCell(row, column, input))
            },
            label = address,
            modifier =
                Modifier.fillMaxWidth().padding(
                    vertical = TetherSpace.space1,
                ),
        )
    }
}

/** Adds a row of blank cells, or a blank cell to the end of every row. */
@Composable
internal fun SheetAddButtons(scope: SheetScope) {
    val sheet = scope.sheet
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_row),
            onClick = {
                scope.update(sheet.copy(rows = sheet.rows + listOf(List(scope.width) { "" })))
            },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_column),
            onClick = {
                scope.update(sheet.copy(rows = sheet.rows.map { it + "" }))
            },
        )
    }
}

/** Deletes the last row or the last column, and moves the cursor back inside the grid. */
@Composable
internal fun SheetDeleteButtons(
    scope: SheetScope,
    cursor: CellCursor,
    onCursor: (CellCursor) -> Unit,
) {
    val sheet = scope.sheet
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_delete_last_row),
            onClick = {
                val last = sheet.rows.lastIndex
                scope.update(
                    sheet.copy(
                        rows = sheet.rows.dropLast(1),
                        formulas = sheet.formulas.filterNot { cellRow(it.cell) == last },
                        cellFormats = sheet.cellFormats.filterNot { cellRow(it.cell) == last },
                    ),
                )
                onCursor(cursor.copy(row = cursor.row.coerceAtMost(last - 1)))
            },
            tone = TextButtonTone.Danger,
            enabled = sheet.rows.size > 1,
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_delete_last_column),
            onClick = {
                val last = scope.width - 1
                scope.update(
                    sheet.copy(
                        rows = sheet.rows.map { it.dropLast(1) },
                        formulas = sheet.formulas.filterNot { cellColumn(it.cell) == last },
                        cellFormats = sheet.cellFormats.filterNot { cellColumn(it.cell) == last },
                    ),
                )
                onCursor(cursor.copy(column = cursor.column.coerceAtMost(last - 1)))
            },
            tone = TextButtonTone.Danger,
            enabled = scope.width > 1,
        )
    }
}
