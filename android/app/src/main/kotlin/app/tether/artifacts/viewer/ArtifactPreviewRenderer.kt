package app.tether.artifacts.viewer

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.TextArtifact
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.files.FilesFailure
import app.tether.files.FilesProblem
import app.tether.preview.PreviewLoad
import app.tether.preview.PreviewWebView
import app.tether.session.MarkdownBlocks

/** Each cell of a table is this wide. Columns line up because every cell has the same width. */
private val CELL_WIDTH: Dp = TetherSize.touchMin * 3

/** A cell shows at most this many lines before it ends in an ellipsis. */
private const val CELL_MAX_LINES = 3

/** The start of the page that centers an SVG image and scales it to the width. */
private const val SVG_PAGE_START =
    "<!DOCTYPE html><html><head>" +
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">" +
        "<style>body{margin:0;min-height:100vh;display:flex;align-items:center;" +
        "justify-content:center}svg{width:100%;height:auto}</style>" +
        "</head><body>"

/** The end of the SVG page. */
private const val SVG_PAGE_END = "</body></html>"

/**
 * Draws the body of one artifact. Each format scrolls by itself, so a caller must not put the
 * result inside a scrolling container.
 */
fun interface ArtifactPreviewRenderer {
    /** Draws [artifact] in the space the caller gives it. */
    @Composable
    fun Render(artifact: TextArtifact)
}

/**
 * The renderer for the six formats. A document uses the transcript's markdown, and a deck shows
 * each slide on a card in a pager. A web page and an SVG image use the preview WebView, which has
 * no project files and no network. A web page may run script, as every preview page does; a
 * picture never does. Code is monospace, and a table is a
 * grid parsed from CSV.
 */
class DefaultArtifactPreviewRenderer : ArtifactPreviewRenderer {
    @Composable
    override fun Render(artifact: TextArtifact) {
        when (artifact.format) {
            ArtifactFormat.Document -> DocumentPreview(artifact.text)
            ArtifactFormat.Slides -> DeckPreview(artifact.text)
            ArtifactFormat.WebPage -> SandboxedPage(framedPage(artifact.text), javaScript = true)
            ArtifactFormat.Image -> SandboxedPage(svgPage(artifact.text), javaScript = false)
            ArtifactFormat.Code -> CodePreview(artifact.language, artifact.text)
            ArtifactFormat.Table -> TablePreview(artifact.text)
        }
    }
}

@Composable
private fun DocumentPreview(text: String) {
    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(TetherSpace.space4),
    ) {
        MarkdownBlocks(source = text)
    }
}

@Composable
private fun SandboxedPage(
    html: String,
    javaScript: Boolean,
) {
    Box(modifier = Modifier.fillMaxSize()) {
        key(html) {
            PreviewWebView(
                load = PreviewLoad.Html(html),
                networkAllowed = { false },
                readFile = { throw FilesFailure(FilesProblem.NotFound) },
                onBlocked = {},
                onAddressBlocked = {},
                javaScriptEnabled = javaScript,
            )
        }
    }
}

@Composable
private fun CodePreview(
    language: String?,
    text: String,
) {
    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(TetherSpace.space4),
    ) {
        val label = language?.takeIf { it.isNotBlank() }
        if (label != null) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = TetherTheme.colors.text2,
            )
        }
        SelectionContainer {
            Text(
                text = text,
                style = TetherTheme.mono,
                color = TetherTheme.colors.text,
            )
        }
    }
}

@Composable
private fun TablePreview(text: String) {
    val rows = remember(text) { padRows(parseCsv(text)) }
    val scroll = rememberScrollState()
    LazyColumn(modifier = Modifier.fillMaxSize().padding(TetherSpace.space4)) {
        rows.firstOrNull()?.let { header ->
            item {
                TableRow(cells = header, scroll = scroll, header = true)
            }
        }
        items(rows.drop(1)) { cells ->
            TableRow(cells = cells, scroll = scroll, header = false)
        }
    }
}

/**
 * One row of the grid. All rows share [scroll], so the columns scroll together when the table is
 * wider than the screen.
 */
@Composable
private fun TableRow(
    cells: List<String>,
    scroll: ScrollState,
    header: Boolean,
) {
    val style =
        if (header) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium
    Row(modifier = Modifier.horizontalScroll(scroll)) {
        cells.forEach { cell ->
            Text(
                text = cell,
                style = style,
                color = TetherTheme.colors.text,
                maxLines = CELL_MAX_LINES,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.width(CELL_WIDTH).padding(TetherSpace.space2),
            )
        }
    }
}

/** Pads short rows with empty cells, so every row has as many cells as the widest row. */
private fun padRows(rows: List<List<String>>): List<List<String>> {
    val columns = rows.maxOfOrNull { it.size } ?: 0
    return rows.map { row -> row + List(columns - row.size) { "" } }
}

/** Wraps [svg] in a page that centers it and scales it to the width. */
private fun svgPage(svg: String): String = SVG_PAGE_START + svg + SVG_PAGE_END
