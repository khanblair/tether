package app.tether.artifacts

import androidx.compose.runtime.staticCompositionLocalOf
import org.json.JSONObject

/** The tool that makes a new artifact. */
const val ARTIFACT_CREATE_TOOL = "artifact_create"

/** The tool that saves a new version of an artifact. */
const val ARTIFACT_UPDATE_TOOL = "artifact_update"

/** The tool that reads an artifact's current text. */
const val ARTIFACT_READ_TOOL = "artifact_read"

/** True for the two tools that leave an artifact behind: create and update. */
fun isArtifactWriteTool(tool: String): Boolean =
    tool == ARTIFACT_CREATE_TOOL || tool == ARTIFACT_UPDATE_TOOL

/**
 * What a finished `artifact_create` or `artifact_update` call returned: the artifact's id, title,
 * format, and the version it just saved.
 */
data class ArtifactToolResult(
    val id: String,
    val title: String,
    val format: ArtifactFormat?,
    val version: Long,
)

/**
 * Reads the JSON a finished artifact tool call returned, or null when [output] is not that JSON
 * (a failed call, a partial stream, or another tool). An unknown format is kept as null.
 */
fun parseArtifactToolResult(output: String): ArtifactToolResult? =
    runCatching {
        val body = JSONObject(output.trim())
        ArtifactToolResult(
            id = body.getString("artifact_id"),
            title = body.optString("title"),
            format = artifactFormatFromWire(body.optString("format")),
            version = body.optLong("version", 1L),
        )
    }.getOrNull()?.takeIf { it.id.isNotBlank() }

/** The format for a wire name such as `webpage`, or null for a name this app does not know. */
fun artifactFormatFromWire(name: String): ArtifactFormat? =
    when (name.lowercase()) {
        "document" -> ArtifactFormat.Document
        "slides" -> ArtifactFormat.Slides
        "webpage" -> ArtifactFormat.WebPage
        "image" -> ArtifactFormat.Image
        "code" -> ArtifactFormat.Code
        "table" -> ArtifactFormat.Table
        else -> null
    }

/**
 * Opens an artifact in the viewer by id. The session route provides the real one, so the tool
 * card in the transcript can open it without the transcript knowing about navigation. The default
 * does nothing.
 */
val LocalArtifactOpener = staticCompositionLocalOf<(String) -> Unit> { {} }
