package app.tether.artifacts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** Chart settings (title, x, y) and a bar preview of the visible rows. */
@Composable
internal fun ChartEditor(
    content: DataContent,
    visible: DataContent,
    onChange: (ArtifactContent) -> Unit,
) {
    val chart =
        content.chart
            ?: ChartData(
                "bar",
                content.columns.firstOrNull().orEmpty(),
                content.columns.getOrNull(1).orEmpty(),
                "",
            )
    ArtifactTextField(
        value = chart.title,
        onValueChange = { onChange(content.copy(chart = chart.copy(title = it))) },
        label = stringResource(R.string.artifacts_editor_chart_title),
        modifier = Modifier.fillMaxWidth(),
    )
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        ArtifactTextField(
            value = chart.x,
            onValueChange = { onChange(content.copy(chart = chart.copy(x = it))) },
            label = stringResource(R.string.artifacts_editor_chart_x),
            modifier = Modifier.weight(1f),
        )
        ArtifactTextField(
            value = chart.y,
            onValueChange = { onChange(content.copy(chart = chart.copy(y = it))) },
            label = stringResource(R.string.artifacts_editor_chart_y),
            modifier = Modifier.weight(1f),
        )
    }
    val yIndex = visible.columns.indexOf(chart.y)
    val numbers =
        visible.rows
            .mapNotNull { row ->
                row.getOrNull(yIndex)?.text?.toFloatOrNull()
            }.take(CHART_LIMIT)
    val max = numbers.maxOrNull()?.coerceAtLeast(1f) ?: 1f
    val series = TetherTheme.chart.series1
    val surface = TetherTheme.colors.surface
    Canvas(modifier = Modifier.fillMaxWidth().heightIn(min = TetherSize.topBar * 4)) {
        drawRect(surface)
        if (numbers.isNotEmpty()) {
            val slot = size.width / numbers.size
            numbers.forEachIndexed { index, value ->
                val height = size.height * (value / max).coerceIn(0f, 1f)
                drawRect(
                    color = series,
                    topLeft =
                        Offset(index * slot + slot * BAR_INSET_FRACTION, size.height - height),
                    size = Size(slot * BAR_WIDTH_FRACTION, height),
                )
            }
        }
    }
}

private const val CHART_LIMIT = 64
private const val BAR_INSET_FRACTION = 0.15f
private const val BAR_WIDTH_FRACTION = 0.7f
