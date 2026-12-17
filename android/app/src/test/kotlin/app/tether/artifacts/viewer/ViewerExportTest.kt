package app.tether.artifacts.viewer

import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.TextArtifactGateway
import app.tether.artifacts.TextSaveResult
import app.tether.artifacts.TextVersion
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewerExportTest {
    private fun extensions(format: ArtifactFormat) = exportChoices(format).map { it.extension }

    @Test
    fun a_document_exports_as_markdown_word_and_pdf() {
        assertEquals(listOf("md", "docx", "pdf"), extensions(ArtifactFormat.Document))
    }

    @Test
    fun a_deck_exports_as_markdown_powerpoint_and_pdf() {
        assertEquals(listOf("md", "pptx", "pdf"), extensions(ArtifactFormat.Slides))
    }

    @Test
    fun a_table_exports_as_csv_and_excel() {
        assertEquals(listOf("csv", "xlsx"), extensions(ArtifactFormat.Table))
    }

    @Test
    fun the_other_formats_have_one_choice_so_they_export_at_once() {
        listOf(ArtifactFormat.WebPage, ArtifactFormat.Image, ArtifactFormat.Code).forEach {
            assertEquals(1, exportChoices(it).size)
        }
    }

    @Test
    fun every_choice_has_a_mime_type_and_the_text_one_comes_first() {
        ArtifactFormat.entries.forEach { format ->
            val choices = exportChoices(format)
            assertTrue(choices.all { it.mime.contains('/') })
            assertEquals(ExportKind.TEXT, choices.first().kind)
        }
    }

    @Test
    fun the_file_name_is_the_title_and_the_extension() {
        assertEquals("Plan.docx", exportFileName("Plan", "docx"))
        assertEquals("artifact.pdf", exportFileName("  ", "pdf"))
    }

    @Test
    fun a_text_choice_writes_the_body_as_utf8() =
        runBlocking {
            val choice = exportChoices(ArtifactFormat.Document).first()
            val bytes = exportBytes(RecordingGateway(), artifact("caf\u00e9"), choice)
            assertEquals("caf\u00e9", bytes.toString(Charsets.UTF_8))
        }

    @Test
    fun an_office_choice_asks_the_core_with_the_text_that_was_shown() =
        runBlocking {
            val gateway = RecordingGateway()
            val choice = exportChoices(ArtifactFormat.Slides).first { it.extension == "pptx" }
            val bytes = exportBytes(gateway, artifact("# Old", ArtifactFormat.Slides), choice)
            assertEquals(listOf("Notes", "Slides", "# Old", "pptx"), gateway.asked)
            assertEquals("core:pptx", bytes.toString(Charsets.UTF_8))
        }
}

private fun artifact(
    text: String,
    format: ArtifactFormat = ArtifactFormat.Document,
) = TextArtifact(
    id = "a1",
    title = "Notes",
    format = format,
    language = null,
    text = text,
    version = 1L,
    createdAtSeconds = 0L,
    updatedAtSeconds = 0L,
    sourceProjectId = null,
    sourceSessionId = null,
)

/** Records what the core was asked to export. The other operations are not part of Export. */
private class RecordingGateway : TextArtifactGateway {
    var asked: List<String> = emptyList()

    override suspend fun exportBody(
        title: String,
        format: ArtifactFormat,
        text: String,
        extension: String,
    ): ByteArray {
        asked = listOf(title, format.name, text, extension)
        return "core:$extension".toByteArray()
    }

    override suspend fun create(
        title: String,
        format: ArtifactFormat,
        text: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): TextArtifact = unused()

    override suspend fun get(id: String): TextArtifact = unused()

    override suspend fun save(
        id: String,
        expectedVersion: Long,
        text: String,
    ): TextSaveResult = unused()

    override suspend fun versions(id: String): List<TextVersion> = unused()

    override suspend fun version(
        id: String,
        number: Long,
    ): TextArtifact = unused()

    override suspend fun restore(
        id: String,
        number: Long,
        expectedVersion: Long,
    ): TextSaveResult = unused()

    private fun unused(): Nothing = error("not part of Export")
}
