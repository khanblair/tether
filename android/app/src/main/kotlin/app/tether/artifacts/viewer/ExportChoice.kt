package app.tether.artifacts.viewer

import androidx.annotation.StringRes
import app.tether.R
import app.tether.artifacts.ArtifactFormat

/** Who writes the bytes of an export: the text itself, the core, or the PDF drawing. */
internal enum class ExportKind { TEXT, CORE, PDF }

/** One file type an artifact can be exported as. [extension] has no dot. */
internal data class ExportChoice(
    @StringRes val label: Int,
    val extension: String,
    val mime: String,
    val kind: ExportKind,
)

private const val OFFICE = "application/vnd.openxmlformats-officedocument"
private const val MIME_WORD = "$OFFICE.wordprocessingml.document"
private const val MIME_POWERPOINT = "$OFFICE.presentationml.presentation"
private const val MIME_EXCEL = "$OFFICE.spreadsheetml.sheet"

private fun text(
    @StringRes label: Int,
    extension: String,
    mime: String,
) = ExportChoice(label, extension, mime, ExportKind.TEXT)

private fun core(
    @StringRes label: Int,
    extension: String,
    mime: String,
) = ExportChoice(label, extension, mime, ExportKind.CORE)

private val MARKDOWN = text(R.string.artifact_viewer_export_markdown, "md", "text/markdown")
private val PDF =
    ExportChoice(R.string.artifact_viewer_export_pdf, "pdf", "application/pdf", ExportKind.PDF)

/**
 * The file types an artifact of [format] exports as, the plain text one first. A format with one
 * choice is exported at once, with no sheet.
 */
internal fun exportChoices(format: ArtifactFormat): List<ExportChoice> =
    when (format) {
        ArtifactFormat.Document ->
            listOf(MARKDOWN, core(R.string.artifact_viewer_export_word, "docx", MIME_WORD), PDF)
        ArtifactFormat.Slides ->
            listOf(
                MARKDOWN,
                core(R.string.artifact_viewer_export_powerpoint, "pptx", MIME_POWERPOINT),
                PDF,
            )
        ArtifactFormat.Table ->
            listOf(
                text(R.string.artifact_viewer_export_csv, "csv", "text/csv"),
                core(R.string.artifact_viewer_export_excel, "xlsx", MIME_EXCEL),
            )
        ArtifactFormat.WebPage ->
            listOf(text(R.string.artifact_viewer_export_html, "html", "text/html"))
        ArtifactFormat.Image ->
            listOf(text(R.string.artifact_viewer_export_svg, "svg", "image/svg+xml"))
        ArtifactFormat.Code ->
            listOf(text(R.string.artifact_viewer_export_text, "txt", "text/plain"))
    }

/** The file name offered in the save picker: the title, or "artifact" when it is blank. */
internal fun exportFileName(
    title: String,
    extension: String,
): String = "${title.ifBlank { "artifact" }}.$extension"
