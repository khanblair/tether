package app.tether.artifacts

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ChipTone
import app.tether.design.components.ListGroup
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace
import java.util.UUID

/** The fixed canvas size, in design units, that every slide's elements are laid out on. */
private const val SLIDE_CANVAS_WIDTH = 1280
private const val SLIDE_CANVAS_HEIGHT = 720

/** Ordered deck editor with a preview and element controls on the selected slide. */
@Composable
internal fun SlidesEditor(
    content: SlideContent,
    preview: Boolean,
    onChange: (ArtifactContent) -> Unit,
    onPreviewChange: (Boolean) -> Unit,
) {
    var selected by remember(content.slides.size) { mutableIntStateOf(0) }
    val previewLabel = stringResource(R.string.artifacts_editor_preview)
    val editLabel = stringResource(R.string.artifacts_editor_edit)
    val index = selected.coerceIn(0, (content.slides.size - 1).coerceAtLeast(0))
    val slide = content.slides.getOrNull(index) ?: return
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        SegmentedControl(
            options = listOf(false, true),
            selected = preview,
            onSelect = onPreviewChange,
            label = { if (it) previewLabel else editLabel },
        )
        SlideTabs(content, index, onSelect = { selected = it })
        if (preview) {
            SlidePresentation(
                slide = slide,
                index = index,
                lastIndex = content.slides.lastIndex,
                onClose = { onPreviewChange(false) },
                onSelect = { selected = it },
            )
        } else {
            SlideEditPanel(content, index, slide, onChange, onSelect = { selected = it })
        }
        if (!preview) {
            PrimaryButton(
                label = stringResource(R.string.artifacts_editor_add_slide),
                onClick = {
                    onChange(content.copy(slides = content.slides + SlideData("", emptyList(), "")))
                    selected = content.slides.size
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun SlideTabs(
    content: SlideContent,
    index: Int,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        content.slides.forEachIndexed { position, item ->
            TetherChip(
                label =
                    item.title.ifBlank {
                        stringResource(
                            R.string.artifacts_editor_slide,
                            position + 1,
                        )
                    },
                tone = if (position == index) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (position == index) TetherIcons.CircleCheck else null,
                onClick = { onSelect(position) },
            )
        }
    }
}

/** Full-screen read-only view of the selected slide, with previous and next controls. */
@Composable
private fun SlidePresentation(
    slide: SlideData,
    index: Int,
    lastIndex: Int,
    onClose: () -> Unit,
    onSelect: (Int) -> Unit,
) {
    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(modifier = Modifier.fillMaxSize(), color = TetherTheme.colors.bg) {
            Column(
                modifier =
                    Modifier
                        .fillMaxSize()
                        .verticalScroll(
                            rememberScrollState(),
                        ).padding(TetherSpace.space4),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                SecondaryButton(
                    label = stringResource(R.string.artifacts_editor_close_presentation),
                    onClick = onClose,
                )
                Text(
                    slide.title,
                    style = MaterialTheme.typography.headlineSmall,
                    color = TetherTheme.colors.text,
                    modifier = Modifier.semantics { heading() },
                )
                slide.body.forEach { line ->
                    Text(
                        line,
                        style = MaterialTheme.typography.bodyLarge,
                        color = TetherTheme.colors.text,
                    )
                }
                DesignEditor(
                    DesignContent(SLIDE_CANVAS_WIDTH, SLIDE_CANVAS_HEIGHT, slide.elements),
                    onChange = {},
                    readOnly = true,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
                    TetherTextButton(
                        label = stringResource(R.string.artifacts_editor_previous_slide),
                        onClick = { onSelect((index - 1).coerceAtLeast(0)) },
                        enabled = index > 0,
                    )
                    TetherTextButton(
                        label = stringResource(R.string.artifacts_editor_next_slide),
                        onClick = {
                            onSelect((index + 1).coerceAtMost(lastIndex))
                        },
                        enabled = index < lastIndex,
                    )
                }
            }
        }
    }
}

/** The editable fields, the element canvas, and the move, copy and remove controls. */
@Composable
private fun SlideEditPanel(
    content: SlideContent,
    index: Int,
    slide: SlideData,
    onChange: (ArtifactContent) -> Unit,
    onSelect: (Int) -> Unit,
) {
    ListGroup {
        Column(
            modifier = Modifier.padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            ArtifactTextField(
                value = slide.title,
                onValueChange = { updated ->
                    onChange(content.replace(index, slide.copy(title = updated)))
                },
                label = stringResource(R.string.artifacts_editor_title),
                modifier = Modifier.fillMaxWidth(),
            )
            ArtifactTextField(
                value = slide.body.joinToString("\n"),
                onValueChange = { updated ->
                    onChange(content.replace(index, slide.copy(body = updated.lines())))
                },
                label = stringResource(R.string.artifacts_editor_text),
                singleLine = false,
                modifier = Modifier.fillMaxWidth(),
            )
            ArtifactTextField(
                value = slide.notes,
                onValueChange = { updated ->
                    onChange(content.replace(index, slide.copy(notes = updated)))
                },
                label = stringResource(R.string.artifacts_editor_slide_notes),
                singleLine = false,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
    DesignEditor(
        content = DesignContent(SLIDE_CANVAS_WIDTH, SLIDE_CANVAS_HEIGHT, slide.elements),
        onChange = { changed ->
            val canvas = changed as DesignContent
            onChange(content.replace(index, slide.copy(elements = canvas.elements)))
        },
    )
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_move_up),
            onClick = {
                onChange(content.copy(slides = content.slides.swap(index, index - 1)))
                onSelect(index - 1)
            },
            enabled = index > 0,
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_move_down),
            onClick = {
                onChange(content.copy(slides = content.slides.swap(index, index + 1)))
                onSelect(index + 1)
            },
            enabled = index + 1 < content.slides.size,
        )
    }
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_duplicate_slide),
            onClick = {
                onChange(
                    content.copy(
                        slides =
                            content.slides.toMutableList().apply {
                                add(index + 1, slide.duplicated())
                            },
                    ),
                )
                onSelect(index + 1)
            },
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_remove),
            onClick = {
                if (content.slides.size > 1) {
                    onChange(
                        content.copy(
                            slides =
                                content.slides.filterIndexed { position, _ ->
                                    position != index
                                },
                        ),
                    )
                    onSelect((index - 1).coerceAtLeast(0))
                }
            },
            tone = TextButtonTone.Danger,
            enabled = content.slides.size > 1,
        )
    }
}

/** A copy of this slide with new ids for the slide and each of its elements. */
private fun SlideData.duplicated(): SlideData =
    copy(
        id = newId(),
        elements =
            elements.map { element ->
                element.copy(id = newId())
            },
    )

private fun newId(): String = UUID.randomUUID().toString()

private fun SlideContent.replace(
    index: Int,
    updated: SlideData,
): SlideContent = copy(slides = slides.toMutableList().apply { set(index, updated) })
