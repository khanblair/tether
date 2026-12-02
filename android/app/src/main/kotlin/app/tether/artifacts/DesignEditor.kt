package app.tether.artifacts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace

/** Design editor: zoom, touch canvas, add-element toolbar, and the selected element's fields. */
@Composable
internal fun DesignEditor(
    content: DesignContent,
    onChange: (ArtifactContent) -> Unit,
    readOnly: Boolean = false,
) {
    var selected by remember(content.elements.size) { mutableIntStateOf(-1) }
    var zoom by remember { mutableFloatStateOf(1f) }
    val picker = rememberDesignImagePicker(content, onChange) { selected = it }
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        DesignZoomRow(zoom = zoom, onZoomChange = { zoom = it })
        DesignCanvas(
            content = content,
            zoom = zoom,
            readOnly = readOnly,
            selectedIndex = { selected },
            onSelect = { selected = it },
            onChange = onChange,
        )
        if (!readOnly) {
            DesignToolbar(
                onAddShape = { element -> selected = addDesignElement(content, element, onChange) },
                onAddImage = { picker.launch("image/*") },
            )
            content.elements.getOrNull(selected)?.let { element ->
                ElementFields(
                    element = element,
                    index = selected,
                    count = content.elements.size,
                    onUpdate = { updated ->
                        onChange(
                            content.copy(
                                elements =
                                    content.elements.toMutableList().apply {
                                        set(
                                            selected,
                                            updated,
                                        )
                                    },
                            ),
                        )
                    },
                    onMove = { target ->
                        onChange(content.copy(elements = content.elements.swap(selected, target)))
                        selected =
                            target
                    },
                    onRemove = {
                        onChange(
                            content.copy(
                                elements =
                                    content.elements.filterIndexed { index, _ ->
                                        index !=
                                            selected
                                    },
                            ),
                        )
                        selected = -1
                    },
                )
            }
        }
    }
}

@Composable
private fun DesignZoomRow(
    zoom: Float,
    onZoomChange: (Float) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_zoom_out),
            onClick = { onZoomChange((zoom - ZOOM_STEP).coerceAtLeast(MIN_ZOOM)) },
            enabled = zoom > MIN_ZOOM,
        )
        Text(
            text = "${(zoom * 100).toInt()}%",
            style = MaterialTheme.typography.labelLarge,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(TetherSpace.space3),
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_zoom_in),
            onClick = { onZoomChange((zoom + ZOOM_STEP).coerceAtMost(MAX_ZOOM)) },
            enabled = zoom < MAX_ZOOM,
        )
    }
}

@Composable
private fun ElementFields(
    element: DesignElementData,
    index: Int,
    count: Int,
    onUpdate: (DesignElementData) -> Unit,
    onMove: (Int) -> Unit,
    onRemove: () -> Unit,
) {
    ListGroup {
        Column(
            modifier = Modifier.padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            listOf(
                R.string.artifacts_editor_x to element.x,
                R.string.artifacts_editor_y to element.y,
                R.string.artifacts_editor_width to element.width,
                R.string.artifacts_editor_height to element.height,
            ).forEachIndexed { field, (label, value) ->
                ArtifactTextField(
                    value = value.toString(),
                    onValueChange = { input ->
                        input.toFloatOrNull()?.let { number ->
                            onUpdate(
                                when (field) {
                                    0 -> element.copy(x = number.coerceAtLeast(0f))
                                    1 -> element.copy(y = number.coerceAtLeast(0f))
                                    2 -> element.copy(width = number.coerceAtLeast(1f))
                                    else -> element.copy(height = number.coerceAtLeast(1f))
                                },
                            )
                        }
                    },
                    label = stringResource(label),
                    modifier = Modifier.fillMaxWidth(),
                    keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal,
                )
            }
            ArtifactTextField(
                value = element.fill.orEmpty(),
                onValueChange = { onUpdate(element.copy(fill = it)) },
                label = stringResource(R.string.artifacts_editor_fill),
                modifier = Modifier.fillMaxWidth(),
            )
            if (element.kind == "text") {
                ArtifactTextField(
                    value = element.text.orEmpty(),
                    onValueChange = { onUpdate(element.copy(text = it)) },
                    label = stringResource(R.string.artifacts_editor_text),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (element.kind == "path") {
                ArtifactTextField(
                    value = element.path.orEmpty(),
                    onValueChange = { onUpdate(element.copy(path = it)) },
                    label = stringResource(R.string.artifacts_editor_path_data),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Row {
                TetherTextButton(
                    label =
                        stringResource(
                            R.string.artifacts_editor_move_down,
                        ),
                    onClick = {
                        onMove(
                            index - 1,
                        )
                    },
                    enabled = index > 0,
                )
                TetherTextButton(
                    label =
                        stringResource(
                            R.string.artifacts_editor_move_up,
                        ),
                    onClick = {
                        onMove(
                            index + 1,
                        )
                    },
                    enabled = index + 1 < count,
                )
                TetherTextButton(
                    label = stringResource(R.string.artifacts_editor_remove),
                    onClick = onRemove,
                    tone = TextButtonTone.Danger,
                )
            }
        }
    }
}

private const val ZOOM_STEP = 0.25f
private const val MIN_ZOOM = 0.5f
private const val MAX_ZOOM = 2f
