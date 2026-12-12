package app.tether.artifacts

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.DangerButton
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace
import org.json.JSONArray

/** Workbook grid with formula entry, evaluated saved values, row/column edits, and sort. */
@Composable
internal fun SheetsEditor(
    content: SheetContent,
    artifactId: String,
    revision: Long,
    dirty: Boolean,
    gateway: ArtifactGateway,
    onChange: (ArtifactContent) -> Unit,
) {
    var selected by remember(content.sheets.size) { mutableIntStateOf(0) }
    val index = selected.coerceIn(0, (content.sheets.size - 1).coerceAtLeast(0))
    val sheet = content.sheets.getOrNull(index) ?: return
    var evaluated by remember(
        artifactId,
        index,
        revision,
    ) { mutableStateOf<List<List<String>>?>(null) }
    var formulaFailed by remember(artifactId, index, revision) { mutableStateOf(false) }
    var cursor by remember(artifactId, index) { mutableStateOf(CellCursor(0, 0)) }
    LaunchedEffect(artifactId, index, revision) {
        runCatching { gateway.evaluateSheet(artifactId, index) }
            .onSuccess { json -> evaluated = JSONArray(json).arrays().map { row -> row.strings() } }
            .onFailure { formulaFailed = true }
    }
    val scope = SheetScope(content, index, sheet, onChange)
    val address = scope.addressOf(cursor)
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        SheetTabs(content, index, onSelect = { selected = it })
        ArtifactTextField(
            value = sheet.name,
            onValueChange = { scope.update(sheet.copy(name = it)) },
            label = stringResource(R.string.artifacts_editor_sheet_name),
            modifier = Modifier.fillMaxWidth(),
        )
        SheetFormulaBar(scope, cursor, address)
        SheetFormatChooser(scope, address)
        SheetStatus(formulaFailed, dirty, hasFormulas = sheet.formulas.isNotEmpty())
        SheetGrid(scope, evaluated, dirty, cursor, onCursor = { cursor = it })
        SheetAddButtons(scope)
        SheetDeleteButtons(scope, cursor, onCursor = { cursor = it })
        SheetWorkbookButtons(scope, onSelect = { selected = it })
    }
}

/** One sheet being edited: its place in the workbook, the grid width and the save callback. */
internal class SheetScope(
    val content: SheetContent,
    val index: Int,
    val sheet: SheetData,
    val onChange: (ArtifactContent) -> Unit,
) {
    /** The widest row, and at least one column. */
    val width: Int = sheet.rows.maxOfOrNull(List<String>::size)?.coerceAtLeast(1) ?: 1

    fun update(updated: SheetData) = onChange(content.replace(index, updated))

    /** The address of [cursor], clamped to the grid so a removed row or column still shows. */
    fun addressOf(cursor: CellCursor): String {
        val column = cursor.column.coerceAtMost(width - 1)
        val row = cursor.row.coerceAtMost((sheet.rows.size - 1).coerceAtLeast(0)) + 1
        return "${columnName(column)}$row"
    }
}

/** The selected grid cell by zero-based row and column. */
internal data class CellCursor(
    val row: Int,
    val column: Int,
)

@Composable
private fun SheetTabs(
    content: SheetContent,
    index: Int,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        content.sheets.forEachIndexed { position, item ->
            TetherChip(
                label = item.name,
                tone = if (position == index) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (position == index) TetherIcons.CircleCheck else null,
                onClick = { onSelect(position) },
            )
        }
    }
}

@Composable
private fun SheetFormulaBar(
    scope: SheetScope,
    cursor: CellCursor,
    address: String,
) {
    ArtifactTextField(
        value = formulaBarValue(scope.sheet, address, cursor),
        onValueChange = { input ->
            scope.update(scope.sheet.updateCell(cursor.row, cursor.column, input))
        },
        label = stringResource(R.string.artifacts_editor_formula_bar, address),
        modifier = Modifier.fillMaxWidth(),
    )
}

/** The formula of the cell at [address] as "=expression", else the cell text. */
private fun formulaBarValue(
    sheet: SheetData,
    address: String,
    cursor: CellCursor,
): String {
    val formula = sheet.formulas.firstOrNull { it.cell.equals(address, ignoreCase = true) }
    val cells = sheet.rows.getOrNull(cursor.row)
    return formula?.expression?.let { "=$it" } ?: cells?.getOrNull(cursor.column).orEmpty()
}

@Composable
private fun SheetFormatChooser(
    scope: SheetScope,
    address: String,
) {
    val sheet = scope.sheet
    val selectedKind =
        sheet.cellFormats.firstOrNull { it.cell.equals(address, ignoreCase = true) }?.kind
            ?: "text"
    val textKindLabel = stringResource(R.string.artifacts_editor_format_text)
    val numberKindLabel = stringResource(R.string.artifacts_editor_format_number)
    val booleanKindLabel = stringResource(R.string.artifacts_editor_format_boolean)
    SegmentedControl(
        options = listOf("text", "number", "boolean"),
        selected = selectedKind,
        onSelect = { kind ->
            val formats =
                sheet.cellFormats.filterNot {
                    it.cell.equals(
                        address,
                        ignoreCase = true,
                    )
                } +
                    CellFormatData(address, kind)
            scope.update(sheet.copy(cellFormats = formats))
        },
        label = { kind ->
            when (kind) {
                "number" -> numberKindLabel
                "boolean" -> booleanKindLabel
                else -> textKindLabel
            }
        },
    )
}

@Composable
private fun SheetStatus(
    formulaFailed: Boolean,
    dirty: Boolean,
    hasFormulas: Boolean,
) {
    if (formulaFailed) {
        InlineBanner(
            text = stringResource(R.string.artifacts_editor_formula_failed),
            tone = BannerTone.Danger,
        )
    } else if (dirty && hasFormulas) {
        Text(
            text = stringResource(R.string.artifacts_editor_save_to_calculate),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}

@Composable
private fun SheetWorkbookButtons(
    scope: SheetScope,
    onSelect: (Int) -> Unit,
) {
    val content = scope.content
    PrimaryButton(
        label = stringResource(R.string.artifacts_editor_add_sheet),
        onClick = {
            scope.onChange(
                content.copy(
                    sheets =
                        content.sheets +
                            SheetData(
                                "${scope.sheet.name} ${content.sheets.size + 1}",
                                listOf(listOf("")),
                            ),
                ),
            )
            onSelect(content.sheets.size)
        },
        modifier = Modifier.fillMaxWidth(),
    )
    DangerButton(
        label = stringResource(R.string.artifacts_editor_remove),
        onClick = {
            if (content.sheets.size > 1) {
                scope.onChange(
                    content.copy(
                        sheets =
                            content.sheets.filterIndexed { position, _ ->
                                position != scope.index
                            },
                    ),
                )
                onSelect((scope.index - 1).coerceAtLeast(0))
            }
        },
        enabled = content.sheets.size > 1,
        modifier = Modifier.fillMaxWidth(),
    )
}

internal fun SheetContent.replace(
    index: Int,
    updated: SheetData,
): SheetContent = copy(sheets = sheets.toMutableList().apply { set(index, updated) })

/** Sorts whole rows and keeps formula definitions, references, and formats with their cells. */
internal fun SheetData.sortedByColumn(column: Int): SheetData {
    val sorted =
        rows.withIndex().sortedWith(
            compareBy(String.CASE_INSENSITIVE_ORDER) {
                it.value.getOrNull(column).orEmpty()
            },
        )
    val newRowByOld = IntArray(rows.size)
    sorted.forEachIndexed { newRow, indexed -> newRowByOld[indexed.index] = newRow }

    fun remapAddress(address: String): String {
        val row = cellRow(address) ?: return address
        return if (row in newRowByOld.indices) {
            "${address.takeWhile(Char::isLetter)}${newRowByOld[row] + 1}"
        } else {
            address
        }
    }
    val reference = Regex("([A-Za-z]+)([0-9]+)")

    fun remapExpression(expression: String): String =
        reference.replace(expression) { match ->
            remapAddress(match.value)
        }
    return copy(
        rows = sorted.map { it.value },
        formulas =
            formulas.map {
                it.copy(cell = remapAddress(it.cell), expression = remapExpression(it.expression))
            },
        cellFormats = cellFormats.map { it.copy(cell = remapAddress(it.cell)) },
    )
}

internal fun SheetData.updateCell(
    row: Int,
    column: Int,
    input: String,
): SheetData {
    val address = "${columnName(column)}${row + 1}"
    val rest = formulas.filterNot { it.cell.equals(address, ignoreCase = true) }
    val nextFormulas =
        if (input.startsWith(
                "=",
            )
        ) {
            rest + FormulaData(address, input.drop(1))
        } else {
            rest
        }
    val nextRows = rows.toMutableList()
    nextRows[row] =
        nextRows[row].toMutableList().apply {
            while (size <= column) add("")
            set(column, if (input.startsWith("=")) "" else input)
        }
    return copy(rows = nextRows, formulas = nextFormulas)
}

private const val LETTERS_IN_ALPHABET = 26

internal fun columnName(index: Int): String {
    var number = index + 1
    val name = StringBuilder()
    while (number > 0) {
        number--
        name.insert(0, ('A'.code + number % LETTERS_IN_ALPHABET).toChar())
        number /= LETTERS_IN_ALPHABET
    }
    return name.toString()
}

internal fun cellRow(address: String): Int? =
    address.dropWhile(Char::isLetter).toIntOrNull()?.minus(1)

internal fun cellColumn(address: String): Int? {
    val letters = address.takeWhile(Char::isLetter).uppercase()
    if (letters.isEmpty()) return null
    return letters.fold(0) { value, char ->
        value * LETTERS_IN_ALPHABET + (char - 'A' + 1)
    } - 1
}

private fun JSONArray.arrays(): List<JSONArray> = (0 until length()).map { getJSONArray(it) }

private fun JSONArray.strings(): List<String> = (0 until length()).map { getString(it) }
