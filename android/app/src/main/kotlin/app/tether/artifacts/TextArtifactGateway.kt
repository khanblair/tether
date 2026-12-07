package app.tether.artifacts

/** The five formats of an agent-made artifact. A format never changes once the artifact exists. */
enum class ArtifactFormat { Document, WebPage, Image, Code, Table }

/** Who saved a version of a text artifact. */
enum class TextAuthor { Agent, You, Restore }

/** A text artifact as the viewer needs it: the body of one version. */
data class TextArtifact(
    val id: String,
    val title: String,
    val format: ArtifactFormat,
    val language: String?,
    val text: String,
    val version: Long,
    val createdAtSeconds: Long,
    val updatedAtSeconds: Long,
    val sourceProjectId: String?,
    val sourceSessionId: String?,
)

/** One saved version in the version list. [bytes] is the size of its body. */
data class TextVersion(
    val number: Long,
    val author: TextAuthor,
    val note: String?,
    val savedAtSeconds: Long,
    val bytes: Long,
)

/** The outcome of saving or restoring a version. */
sealed interface TextSaveResult {
    /** The new version was saved. */
    data class Saved(
        val artifact: TextArtifact,
    ) : TextSaveResult

    /** Someone saved a version after the one that was edited. [latest] is the current one. */
    data class Conflict(
        val latest: TextArtifact,
    ) : TextSaveResult

    /** The body was refused. [message] says why, for example that it is too large. */
    data class Refused(
        val message: String,
    ) : TextSaveResult
}

/**
 * Rust-backed operations on agent-made text artifacts. The agent creates them through its tools,
 * so this gateway has no create. Hand edits save as [TextAuthor.You].
 */
interface TextArtifactGateway {
    /** The current version of the artifact. */
    suspend fun get(id: String): TextArtifact

    /**
     * Saves [text] as the next version. It is refused as a [TextSaveResult.Conflict] when the
     * artifact is no longer at [expectedVersion].
     */
    suspend fun save(
        id: String,
        expectedVersion: Long,
        text: String,
    ): TextSaveResult

    /** The saved versions, newest first. */
    suspend fun versions(id: String): List<TextVersion>

    /** The body of the saved version [number]. */
    suspend fun version(
        id: String,
        number: Long,
    ): TextArtifact

    /** Saves the body of version [number] as a new version. */
    suspend fun restore(
        id: String,
        number: Long,
        expectedVersion: Long,
    ): TextSaveResult

    /** The raw body, for export. [extension] is md, html, svg, csv, or txt. */
    suspend fun export(
        id: String,
        extension: String,
    ): ByteArray
}
