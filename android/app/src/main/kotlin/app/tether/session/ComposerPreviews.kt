package app.tether.session

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.tokens.TetherSpace

private const val SAMPLE_DRAFT = "Fix the failing login test and add a regression test"
private const val SAMPLE_LINES = 6
private const val LARGE_FONT_SCALE = 2f
private const val NARROW_WIDTH = 320

@Composable
private fun ComposerPreview(
    text: String,
    running: Boolean = false,
    canSend: Boolean = text.isNotBlank(),
    staged: Boolean = false,
    maxHeight: Dp = 240.dp,
    fontScale: Float = 1f,
    widthDp: Int? = null,
) {
    val density = LocalDensity.current
    val frame = if (widthDp == null) Modifier.fillMaxWidth() else Modifier.width(widthDp.dp)
    TetherTheme(mode = ThemeMode.Light) {
        CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale)) {
            Column(modifier = frame.padding(TetherSpace.space4)) {
                ComposerFrame {
                    if (staged) StagedImageRow(images = listOf(""), onRemove = {})
                    ComposerRows(
                        plus = { PlusButton(onClick = {}) },
                        field = { rowModifier ->
                            ComposerField(
                                value = TextFieldValue(text, TextRange(text.length)),
                                onValueChange = {},
                                maxHeight = maxHeight,
                                hint = stringResource(R.string.composer_hint),
                                modifier = rowModifier,
                            )
                        },
                        bar = { rowModifier ->
                            ComposerBar(
                                running = running,
                                canSend = canSend,
                                onVoice = {},
                                onStop = {},
                                onSend = {},
                                modifier = rowModifier,
                            )
                        },
                    )
                }
            }
        }
    }
}

@Preview(name = "Empty, light", showBackground = true)
@Composable
internal fun ComposerEmptyPreview() {
    ComposerPreview(text = "")
}

@Preview(name = "Typing, light", showBackground = true)
@Composable
internal fun ComposerTypingPreview() {
    ComposerPreview(text = "Fix the login test")
}

@Preview(name = "Multi-line at the height cap, light", showBackground = true)
@Composable
internal fun ComposerMultiLinePreview() {
    ComposerPreview(
        text = List(SAMPLE_LINES) { "Line ${it + 1} of a long message" }.joinToString("\n"),
        maxHeight = 120.dp,
    )
}

@Preview(name = "Running, Stop, light", showBackground = true)
@Composable
internal fun ComposerRunningPreview() {
    ComposerPreview(text = "", running = true)
}

@Preview(name = "200% font, light", showBackground = true)
@Composable
internal fun ComposerLargeFontPreview() {
    ComposerPreview(text = SAMPLE_DRAFT, fontScale = LARGE_FONT_SCALE)
}

@Preview(name = "320 dp wide, light", showBackground = true)
@Composable
internal fun ComposerNarrowPreview() {
    ComposerPreview(text = SAMPLE_DRAFT, widthDp = NARROW_WIDTH)
}

@Preview(name = "Staged image, light", showBackground = true)
@Composable
internal fun ComposerStagedImagePreview() {
    ComposerPreview(text = SAMPLE_DRAFT, staged = true, canSend = false)
}

@Preview(name = "Send disabled, light", showBackground = true)
@Composable
internal fun ComposerSendDisabledPreview() {
    ComposerPreview(text = "", canSend = false)
}

@Preview(name = "Plus sheet, light", showBackground = true)
@Composable
internal fun PlusSheetPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        PlusSheet(
            draft = "",
            supportsImages = false,
            onDismiss = {},
            onPick = {},
        )
    }
}
