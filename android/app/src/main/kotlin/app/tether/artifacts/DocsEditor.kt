package app.tether.artifacts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace

/** Block-based document editing with read view and all supported Rust block types. */
@Composable
internal fun DocsEditor(
    content: DocContent,
    readMode: Boolean,
    onChange: (ArtifactContent) -> Unit,
    onReadModeChange: (Boolean) -> Unit,
) {
    var addOpen by remember { mutableStateOf(false) }
    val readLabel = stringResource(R.string.artifacts_editor_read)
    val editLabel = stringResource(R.string.artifacts_editor_edit)
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        SegmentedControl(
            options = listOf(false, true),
            selected = readMode,
            onSelect = onReadModeChange,
            label = { if (it) readLabel else editLabel },
        )
        if (readMode) {
            content.blocks.forEach { block -> DocBlockRead(block) }
        } else {
            DocBlocksEditor(content, onChange)
            PrimaryButton(
                label = stringResource(R.string.artifacts_editor_add_block),
                onClick = { addOpen = true },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
    if (addOpen) {
        AddBlockSheet(content, onChange, onDismiss = { addOpen = false })
    }
}

@Composable
private fun DocBlocksEditor(
    content: DocContent,
    onChange: (ArtifactContent) -> Unit,
) {
    content.blocks.forEachIndexed { index, block ->
        DocBlockEditor(
            block = block,
            index = index,
            count = content.blocks.size,
            onUpdate = { updated -> onChange(content.replaceBlock(index, updated)) },
            onMove = { target ->
                onChange(content.copy(blocks = content.blocks.swap(index, target)))
            },
            onRemove = {
                if (content.blocks.size > 1) onChange(content.removeBlock(index))
            },
        )
    }
}

@Composable
private fun AddBlockSheet(
    content: DocContent,
    onChange: (ArtifactContent) -> Unit,
    onDismiss: () -> Unit,
) {
    val firstColumn = stringResource(R.string.artifacts_editor_default_column)
    val secondColumn = stringResource(R.string.artifacts_editor_default_column2)
    TetherSheet(
        title = stringResource(R.string.artifacts_editor_add_block),
        onDismiss = onDismiss,
    ) {
        DOC_KINDS.forEach { kind ->
            ListRow(title = stringResource(kind.labelRes()), onClick = {
                val block = newBlock(kind, firstColumn, secondColumn)
                onChange(content.copy(blocks = content.blocks + block))
                onDismiss()
            })
        }
    }
}

/** A new block of [kind]. A table starts with two headers and one empty row. */
private fun newBlock(
    kind: String,
    firstColumn: String,
    secondColumn: String,
): DocBlock =
    if (kind == "table") {
        DocBlock(
            kind,
            "",
            headers = listOf(firstColumn, secondColumn),
            rows = listOf(listOf("", "")),
        )
    } else {
        DocBlock(kind, "")
    }

private fun DocContent.replaceBlock(
    index: Int,
    updated: DocBlock,
): DocContent = copy(blocks = blocks.toMutableList().apply { set(index, updated) })

private fun DocContent.removeBlock(index: Int): DocContent =
    copy(blocks = blocks.filterIndexed { i, _ -> i != index })

@Composable
private fun DocBlockEditor(
    block: DocBlock,
    index: Int,
    count: Int,
    onUpdate: (DocBlock) -> Unit,
    onMove: (Int) -> Unit,
    onRemove: () -> Unit,
) {
    ListGroup {
        Text(
            text = stringResource(block.kind.labelRes()),
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(TetherSpace.space4),
        )
        if (block.kind == "heading") {
            HeadingLevelButtons(block, onUpdate)
        }
        if (block.kind == "table") {
            TableFields(block, onUpdate)
        } else {
            BlockTextField(block, onUpdate)
        }
        if (block.kind == "code") {
            ArtifactTextField(
                value = block.language,
                onValueChange = { onUpdate(block.copy(language = it)) },
                label = stringResource(R.string.artifacts_editor_code_language),
                modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            )
        }
        if (block.kind == "link" || block.kind == "image") {
            ArtifactTextField(
                value = block.url,
                onValueChange = { onUpdate(block.copy(url = it)) },
                label = stringResource(R.string.artifacts_editor_url),
                modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            )
        }
        BlockMoveButtons(index, count, onMove, onRemove)
    }
}

@Composable
private fun HeadingLevelButtons(
    block: DocBlock,
    onUpdate: (DocBlock) -> Unit,
) {
    Row(modifier = Modifier.padding(horizontal = TetherSpace.space4)) {
        for (level in 1..MAX_HEADING_LEVEL) {
            TetherTextButton(
                label = "H$level",
                onClick = { onUpdate(block.copy(level = level)) },
                enabled =
                    block.level != level,
            )
        }
    }
}

/** The headers and rows fields of a table. Rows are padded to the header width. */
@Composable
private fun TableFields(
    block: DocBlock,
    onUpdate: (DocBlock) -> Unit,
) {
    ArtifactTextField(
        value = block.headers.joinToString(","),
        onValueChange = { value -> onUpdate(block.copy(headers = value.split(','))) },
        label = stringResource(R.string.artifacts_editor_table_headers),
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    )
    ArtifactTextField(
        value = block.rows.joinToString("\n") { it.joinToString(",") },
        onValueChange = { value ->
            val width = block.headers.size
            val rows =
                value.lines().map { line ->
                    line.split(',').take(width).let {
                        it +
                            List((width - it.size).coerceAtLeast(0)) { "" }
                    }
                }
            onUpdate(block.copy(rows = rows))
        },
        label = stringResource(R.string.artifacts_editor_table_rows),
        singleLine = false,
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    )
}

/** The main text field of a block. An image uses its alt text as the label. */
@Composable
private fun BlockTextField(
    block: DocBlock,
    onUpdate: (DocBlock) -> Unit,
) {
    ArtifactTextField(
        value = block.text,
        onValueChange = { onUpdate(block.copy(text = it)) },
        label =
            stringResource(
                if (block.kind ==
                    "image"
                ) {
                    R.string.artifacts_editor_image_alt
                } else {
                    R.string.artifacts_editor_text
                },
            ),
        singleLine =
            block.kind == "heading" || block.kind == "image" || block.kind == "link",
        modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
    )
}

@Composable
private fun BlockMoveButtons(
    index: Int,
    count: Int,
    onMove: (Int) -> Unit,
    onRemove: () -> Unit,
) {
    Row(modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_move_up),
            onClick = { onMove(index - 1) },
            enabled = index > 0,
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_move_down),
            onClick = { onMove(index + 1) },
            enabled = index + 1 < count,
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_remove),
            onClick = onRemove,
            tone = TextButtonTone.Danger,
            enabled = count > 1,
        )
    }
}

@Composable
private fun DocBlockRead(block: DocBlock) {
    when (block.kind) {
        "heading" ->
            Text(
                block.text,
                style = MaterialTheme.typography.headlineSmall,
                color = TetherTheme.colors.text,
                modifier = Modifier.semantics { heading() },
            )
        "table" ->
            ListGroup {
                Text(
                    block.headers.joinToString("  |  "),
                    modifier = Modifier.padding(TetherSpace.space3),
                    color = TetherTheme.colors.text,
                )
                HorizontalDivider(color = TetherTheme.colors.line)
                block.rows.forEach { row ->
                    Text(
                        row.joinToString("  |  "),
                        modifier = Modifier.padding(TetherSpace.space3),
                        color = TetherTheme.colors.text2,
                    )
                }
            }
        "bullet" ->
            Text(
                "• ${block.text}",
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text,
            )
        "code" ->
            Text(
                block.text,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
        "image" ->
            Text(
                block.text.ifBlank {
                    block.url
                },
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
        "link" ->
            Text(
                block.text.ifBlank {
                    block.url
                },
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text,
            )
        else ->
            Text(
                block.text,
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text,
            )
    }
}

private const val MAX_HEADING_LEVEL = 3

private val DOC_KINDS = listOf("paragraph", "heading", "bullet", "code", "link", "image", "table")

private fun String.labelRes(): Int =
    when (this) {
        "heading" -> R.string.artifacts_editor_heading
        "bullet" -> R.string.artifacts_editor_bullet
        "code" -> R.string.artifacts_editor_code
        "link" -> R.string.artifacts_editor_link
        "image" -> R.string.artifacts_editor_image
        "table" -> R.string.artifacts_editor_table
        else -> R.string.artifacts_editor_paragraph
    }

internal fun <T> List<T>.swap(
    from: Int,
    to: Int,
): List<T> =
    toMutableList().apply {
        if (from in indices && to in indices) add(to, removeAt(from))
    }
