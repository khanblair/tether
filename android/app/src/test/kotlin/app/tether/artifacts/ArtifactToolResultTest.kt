package app.tether.artifacts

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ArtifactToolResultTest {
    @Test
    fun a_full_create_result_is_read_in_full() {
        val result =
            parseArtifactToolResult(
                """{"artifact_id":"a1","title":"Bakery page","format":"webpage","version":1}""",
            )
        assertEquals(
            ArtifactToolResult(
                id = "a1",
                title = "Bakery page",
                format = ArtifactFormat.WebPage,
                version = 1L,
            ),
            result,
        )
    }

    @Test
    fun a_result_without_an_artifact_id_is_not_a_result() {
        assertNull(parseArtifactToolResult("""{"title":"Bakery page","version":1}"""))
    }

    @Test
    fun output_that_is_not_json_is_not_a_result() {
        assertNull(parseArtifactToolResult("Artifact saved."))
        assertNull(parseArtifactToolResult(""))
    }

    @Test
    fun an_unknown_format_is_kept_as_null() {
        val result =
            parseArtifactToolResult(
                """{"artifact_id":"a2","title":"Sheet","format":"spreadsheet","version":3}""",
            )
        assertEquals(null, result?.format)
        assertEquals("a2", result?.id)
        assertEquals(3L, result?.version)
    }
}
