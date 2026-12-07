package app.tether.session.tools

import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactToolResult
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ArtifactCardResultTest {
    private val output =
        """{"artifact_id":"a1","title":"Bakery page","format":"webpage","version":2}"""

    private fun call(
        tool: String,
        status: ToolStatus = ToolStatus.Succeeded,
        output: String = this.output,
    ) = ToolCallUi("c", tool, "artifact: a1", status, output, false)

    @Test
    fun a_succeeded_create_or_update_shows_as_a_card() {
        val expected =
            ArtifactToolResult("a1", "Bakery page", ArtifactFormat.WebPage, 2L)
        assertEquals(expected, artifactCardResult(call("artifact_create")))
        assertEquals(expected, artifactCardResult(call("artifact_update")))
    }

    @Test
    fun a_running_failed_or_denied_artifact_call_keeps_the_normal_card() {
        assertNull(artifactCardResult(call("artifact_create", status = ToolStatus.Running)))
        assertNull(artifactCardResult(call("artifact_update", status = ToolStatus.Failed)))
        assertNull(artifactCardResult(call("artifact_create", status = ToolStatus.Denied)))
    }

    @Test
    fun a_read_and_other_tools_never_show_an_artifact_card() {
        assertNull(artifactCardResult(call("artifact_read")))
        assertNull(artifactCardResult(call("read_file")))
    }

    @Test
    fun a_succeeded_create_whose_output_is_not_the_artifact_json_is_not_a_card() {
        assertNull(artifactCardResult(call("artifact_create", output = "Saved.")))
    }
}
