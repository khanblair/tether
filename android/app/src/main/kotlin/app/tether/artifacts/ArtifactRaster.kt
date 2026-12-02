package app.tether.artifacts

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.pdf.PdfDocument
import android.util.Base64
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.PathParser
import androidx.core.graphics.createBitmap
import androidx.core.graphics.toColorInt
import app.tether.design.tokens.TetherTokens
import java.io.ByteArrayOutputStream

/** Renders design and chart payloads to a real PNG using the Android drawing stack. */
internal fun renderArtifactPng(payloadJson: String): ByteArray {
    val content = ArtifactContent.fromJson(payloadJson)
    val bitmap =
        when (content) {
            is DesignContent -> renderDesign(content)
            is DataContent -> renderChart(content)
            else -> error("PNG export requires a design or data artifact")
        }
    return ByteArrayOutputStream().use { output ->
        check(bitmap.compress(Bitmap.CompressFormat.PNG, PNG_QUALITY, output))
        bitmap.recycle()
        output.toByteArray()
    }
}

/** Renders every saved slide element, including paths and embedded images, into a PDF page. */
internal fun renderSlideDeckPdf(payloadJson: String): ByteArray {
    val deck =
        ArtifactContent.fromJson(payloadJson) as? SlideContent
            ?: error("PDF deck export requires slides")
    val document = PdfDocument()
    return try {
        deck.slides.forEachIndexed { index, slide ->
            val page =
                document.startPage(
                    PdfDocument.PageInfo
                        .Builder(
                            SLIDE_WIDTH,
                            SLIDE_HEIGHT,
                            index + 1,
                        ).create(),
                )
            val bitmap = renderDesign(DesignContent(SLIDE_WIDTH, SLIDE_HEIGHT, slide.elements))
            page.canvas.drawBitmap(bitmap, 0f, 0f, null)
            bitmap.recycle()
            val paint =
                Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = Color.BLACK
                    textSize = SLIDE_TITLE_SIZE
                }
            page.canvas.drawText(
                slide.title.take(MAX_LABEL_LENGTH),
                SLIDE_MARGIN,
                SLIDE_TITLE_BASELINE,
                paint,
            )
            paint.textSize = SLIDE_BODY_SIZE
            slide.body.take(MAX_SLIDE_LINES).forEachIndexed { line, text ->
                page.canvas.drawText(
                    text.take(MAX_LABEL_LENGTH),
                    SLIDE_MARGIN,
                    SLIDE_BODY_BASELINE + line * SLIDE_LINE_HEIGHT,
                    paint,
                )
            }
            document.finishPage(page)
        }
        ByteArrayOutputStream().use { output ->
            document.writeTo(output)
            output.toByteArray()
        }
    } finally {
        document.close()
    }
}

private fun renderDesign(content: DesignContent): Bitmap {
    require(content.width in 1..MAX_DIMENSION && content.height in 1..MAX_DIMENSION)
    val bitmap = createBitmap(content.width, content.height)
    val canvas = Canvas(bitmap)
    canvas.drawColor(Color.WHITE)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    content.elements.forEach { element ->
        paint.color = parseColor(element.fill)
        paint.style = Paint.Style.FILL
        drawElement(canvas, paint, element)
    }
    return bitmap
}

private fun drawElement(
    canvas: Canvas,
    paint: Paint,
    element: DesignElementData,
) {
    val rect =
        RectF(element.x, element.y, element.x + element.width, element.y + element.height)
    when (element.kind) {
        "rect" -> canvas.drawRect(rect, paint)
        "ellipse" -> canvas.drawOval(rect, paint)
        "path" -> drawPathElement(canvas, paint, element.path)
        "text" -> drawTextElement(canvas, paint, element)
        "image" -> drawImageElement(canvas, paint, element.source, rect)
    }
}

private fun drawPathElement(
    canvas: Canvas,
    paint: Paint,
    pathData: String?,
) {
    val path =
        pathData?.let {
            runCatching { PathParser.createPathFromPathData(it) }.getOrNull()
        } ?: return
    paint.style = Paint.Style.STROKE
    paint.strokeWidth = PATH_STROKE
    canvas.drawPath(path, paint)
}

private fun drawTextElement(
    canvas: Canvas,
    paint: Paint,
    element: DesignElementData,
) {
    paint.textSize = element.height.coerceIn(MIN_TEXT_SIZE, MAX_TEXT_SIZE)
    canvas.drawText(
        element.text.orEmpty().take(MAX_LABEL_LENGTH),
        element.x,
        element.y + element.height,
        paint,
    )
}

private fun drawImageElement(
    canvas: Canvas,
    paint: Paint,
    source: String?,
    rect: RectF,
) {
    val encoded = source?.substringAfter(",", "") ?: ""
    val bytes = runCatching { Base64.decode(encoded, Base64.DEFAULT) }.getOrNull()
    val image = bytes?.let { BitmapFactory.decodeByteArray(it, 0, it.size) } ?: return
    canvas.drawBitmap(image, null, rect, paint)
    image.recycle()
}

private fun renderChart(content: DataContent): Bitmap {
    val bitmap = createBitmap(CHART_WIDTH, CHART_HEIGHT)
    val canvas = Canvas(bitmap)
    canvas.drawColor(Color.WHITE)
    val chart = content.chart
    if (chart != null && content.columns.indexOf(chart.y) >= 0) {
        drawChart(canvas, content, chart)
    }
    return bitmap
}

private fun drawChart(
    canvas: Canvas,
    content: DataContent,
    chart: ChartData,
) {
    val yIndex = content.columns.indexOf(chart.y)
    val xIndex = content.columns.indexOf(chart.x)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    paint.color = Color.BLACK
    paint.textSize = CHART_TITLE_SIZE
    canvas.drawText(chart.title.take(MAX_LABEL_LENGTH), CHART_MARGIN, CHART_TITLE_BASELINE, paint)
    val rows = chartRows(content.rows, xIndex, yIndex)
    if (rows.isNotEmpty()) drawBars(canvas, paint, rows)
}

/** Label and number per row. Rows without a finite number in the value column are skipped. */
private fun chartRows(
    rows: List<List<DataValue>>,
    xIndex: Int,
    yIndex: Int,
): List<Pair<String, Float>> =
    rows.take(MAX_BARS).mapNotNull { row ->
        val value =
            row
                .getOrNull(yIndex)
                ?.text
                ?.toFloatOrNull()
                ?.takeIf(Float::isFinite)
                ?: return@mapNotNull null
        row.getOrNull(xIndex)?.text.orEmpty() to value
    }

private fun drawBars(
    canvas: Canvas,
    paint: Paint,
    rows: List<Pair<String, Float>>,
) {
    val maximum = rows.maxOf { it.second }.coerceAtLeast(1f)
    val barWidth = (CHART_WIDTH - CHART_MARGIN * 2f) / rows.size
    rows.forEachIndexed { index, (label, value) ->
        val left = CHART_MARGIN + index * barWidth
        val height = value.coerceAtLeast(0f) / maximum * CHART_PLOT_HEIGHT
        paint.color =
            TetherTokens.light.chart.series1
                .toArgb()
        canvas.drawRect(
            left + BAR_GAP,
            CHART_BASELINE - height,
            left + barWidth - BAR_GAP,
            CHART_BASELINE,
            paint,
        )
        paint.color = Color.BLACK
        paint.textSize = CHART_LABEL_SIZE
        canvas.drawText(
            label.take(MAX_AXIS_LABEL),
            left + BAR_GAP,
            CHART_BASELINE + CHART_LABEL_OFFSET,
            paint,
        )
    }
}

private fun parseColor(value: String?): Int =
    runCatching { (value ?: "#202020").toColorInt() }.getOrDefault(Color.DKGRAY)

private const val MAX_DIMENSION = 4096
private const val PNG_QUALITY = 100
private const val MAX_LABEL_LENGTH = 100
private const val MIN_TEXT_SIZE = 8f
private const val MAX_TEXT_SIZE = 72f
private const val PATH_STROKE = 3f
private const val CHART_WIDTH = 640
private const val CHART_HEIGHT = 360
private const val CHART_MARGIN = 36f
private const val CHART_TITLE_SIZE = 22f
private const val CHART_TITLE_BASELINE = 36f
private const val CHART_PLOT_HEIGHT = 230f
private const val CHART_BASELINE = 300f
private const val CHART_LABEL_SIZE = 12f
private const val CHART_LABEL_OFFSET = 20f
private const val BAR_GAP = 3f
private const val MAX_BARS = 32
private const val MAX_AXIS_LABEL = 8
private const val SLIDE_WIDTH = 1280
private const val SLIDE_HEIGHT = 720
private const val SLIDE_MARGIN = 40f
private const val SLIDE_TITLE_SIZE = 32f
private const val SLIDE_TITLE_BASELINE = 50f
private const val SLIDE_BODY_SIZE = 20f
private const val SLIDE_BODY_BASELINE = 100f
private const val SLIDE_LINE_HEIGHT = 28f
private const val MAX_SLIDE_LINES = 8
