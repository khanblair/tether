package app.tether.artifacts

import android.graphics.BitmapFactory
import android.graphics.Paint
import android.graphics.RectF
import android.util.Base64
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.core.graphics.toColorInt
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * Touch surface for a design. A tap selects the element under the finger; a drag moves the
 * selected element. [selectedIndex] is read live inside the gesture handlers.
 */
@Composable
internal fun DesignCanvas(
    content: DesignContent,
    zoom: Float,
    readOnly: Boolean,
    selectedIndex: () -> Int,
    onSelect: (Int) -> Unit,
    onChange: (ArtifactContent) -> Unit,
) {
    var canvasSize by remember { mutableStateOf(IntSize.Zero) }
    var dragging by remember { mutableStateOf<DesignContent?>(null) }
    val colors = TetherTheme.colors
    val scale = designScale(canvasSize.width, content.width, zoom)
    val shown = dragging ?: content
    Canvas(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.topBar * 4)
                .border(TetherBorder.hairline, colors.line, RoundedCornerShape(TetherRadius.md))
                .onSizeChanged { canvasSize = it }
                .pointerInput(content, canvasSize, zoom, readOnly) {
                    if (!readOnly) {
                        detectTapGestures { tap ->
                            onSelect(hitTest(content.elements, tap, scale))
                        }
                    }
                }.pointerInput(content, canvasSize, zoom, readOnly) {
                    if (!readOnly) {
                        detectDragGestures(
                            onDragStart = { tap ->
                                onSelect(hitTest(content.elements, tap, scale))
                            },
                            onDragEnd = {
                                dragging?.let(onChange)
                                dragging = null
                            },
                            onDragCancel = { dragging = null },
                        ) { change, drag ->
                            change.consume()
                            val current = dragging ?: content
                            val index = selectedIndex()
                            if (index in current.elements.indices) {
                                dragging = current.movedElement(index, drag, scale)
                            }
                        }
                    }
                },
    ) {
        drawRect(colors.surface)
        shown.elements.forEachIndexed { index, element ->
            val fill = element.fill?.let { parseFill(it, colors.tonal) } ?: colors.tonal
            drawElementBody(element, scale, fill)
            if (index == selectedIndex() && !readOnly) {
                drawSelectionOutline(element, scale, colors.accent)
            }
            drawElementLabel(element, scale, colors.text)
        }
    }
}

private fun designScale(
    canvasWidth: Int,
    contentWidth: Int,
    zoom: Float,
): Float =
    if (canvasWidth > 0 && contentWidth > 0) {
        canvasWidth.toFloat() / contentWidth * zoom
    } else {
        1f
    }

private fun DesignContent.movedElement(
    index: Int,
    drag: Offset,
    scale: Float,
): DesignContent {
    val element = elements[index]
    return copy(
        elements =
            elements.toMutableList().apply {
                set(
                    index,
                    element.copy(
                        x = (element.x + drag.x / scale).coerceAtLeast(0f),
                        y = (element.y + drag.y / scale).coerceAtLeast(0f),
                    ),
                )
            },
    )
}

private fun DrawScope.drawElementBody(
    element: DesignElementData,
    scale: Float,
    fill: Color,
) {
    val topLeft = Offset(element.x * scale, element.y * scale)
    val size = Size(element.width * scale, element.height * scale)
    when (element.kind) {
        "rect" -> drawRect(fill, topLeft, size)
        "ellipse" -> drawOval(fill, topLeft, size)
        "path" -> element.path?.let { drawPathStroke(it, fill, scale) }
        "image" -> drawImageSource(element.source, topLeft, size)
    }
}

private fun DrawScope.drawPathStroke(
    pathData: String,
    color: Color,
    scale: Float,
) {
    drawIntoCanvas { canvas ->
        runCatching {
            val path =
                androidx.core.graphics.PathParser
                    .createPathFromPathData(pathData)
            val argb = color.toArgb()
            val paint =
                Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    this.color = argb
                    style = Paint.Style.STROKE
                    strokeWidth = 3.dp.toPx()
                }
            canvas.nativeCanvas.save()
            canvas.nativeCanvas.scale(scale, scale)
            canvas.nativeCanvas.drawPath(path, paint)
            canvas.nativeCanvas.restore()
        }
    }
}

private fun DrawScope.drawImageSource(
    source: String?,
    topLeft: Offset,
    size: Size,
) {
    val data = source?.takeIf { it.startsWith("data:image/") } ?: return
    drawIntoCanvas { canvas ->
        runCatching {
            val bytes = Base64.decode(data.substringAfter(","), Base64.DEFAULT)
            val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
            if (bitmap != null) {
                val target =
                    RectF(topLeft.x, topLeft.y, topLeft.x + size.width, topLeft.y + size.height)
                canvas.nativeCanvas.drawBitmap(
                    bitmap,
                    null,
                    target,
                    Paint(Paint.FILTER_BITMAP_FLAG),
                )
                bitmap.recycle()
            }
        }
    }
}

private fun DrawScope.drawSelectionOutline(
    element: DesignElementData,
    scale: Float,
    accent: Color,
) {
    drawRect(
        accent,
        Offset(element.x * scale, element.y * scale),
        Size(element.width * scale, element.height * scale),
        style = Stroke(width = 2.dp.toPx()),
    )
}

private fun DrawScope.drawElementLabel(
    element: DesignElementData,
    scale: Float,
    textColor: Color,
) {
    val label = element.text?.takeIf(String::isNotBlank) ?: return
    drawIntoCanvas { canvas ->
        val argb = textColor.toArgb()
        val paint =
            Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = argb
                textSize = TetherSpace.space4.toPx()
            }
        canvas.nativeCanvas.drawText(
            label.take(MAX_LABEL_CHARS),
            element.x * scale + TetherSpace.space2.toPx(),
            element.y * scale + TetherSpace.space5.toPx(),
            paint,
        )
    }
}

private fun hitTest(
    elements: List<DesignElementData>,
    point: Offset,
    scale: Float,
): Int =
    elements.indices.reversed().firstOrNull { index ->
        val item = elements[index]
        point.x / scale in item.x..(item.x + item.width) &&
            point.y / scale in item.y..(item.y + item.height)
    } ?: -1

private fun parseFill(
    value: String,
    fallback: Color,
): Color =
    runCatching {
        Color(value.toColorInt())
    }.getOrElse { fallback }

private const val MAX_LABEL_CHARS = 100
