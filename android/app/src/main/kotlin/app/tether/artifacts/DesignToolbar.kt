package app.tether.artifacts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace

/** Buttons that add a shape, text, path, or image. The caller selects the new element. */
@Composable
internal fun DesignToolbar(
    onAddShape: (DesignElementData) -> Unit,
    onAddImage: () -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        PrimaryButton(
            label = stringResource(R.string.artifacts_editor_add_shape),
            onClick = { onAddShape(newElement("rect", width = 200f, height = 120f)) },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_ellipse),
            onClick = { onAddShape(newElement("ellipse", width = 200f, height = 120f)) },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_text),
            onClick = { onAddShape(newElement("text", width = 200f, height = 80f, text = "")) },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_add_path),
            onClick = {
                onAddShape(
                    newElement("path", width = 200f, height = 120f, path = "M 40 40 L 240 160"),
                )
            },
        )
    }
    TetherTextButton(
        label = stringResource(R.string.artifacts_editor_add_image),
        onClick = onAddImage,
    )
}

/** Appends an element and returns its index, which the caller uses as the new selection. */
internal fun addDesignElement(
    content: DesignContent,
    element: DesignElementData,
    onChange: (ArtifactContent) -> Unit,
): Int {
    onChange(content.copy(elements = content.elements + element))
    return content.elements.size
}

private fun newElement(
    kind: String,
    width: Float,
    height: Float,
    text: String? = null,
    path: String? = null,
): DesignElementData =
    DesignElementData(
        kind = kind,
        x = 40f,
        y = 40f,
        width = width,
        height = height,
        text = text,
        path = path,
    )
