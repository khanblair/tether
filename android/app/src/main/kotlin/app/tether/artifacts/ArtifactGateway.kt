package app.tether.artifacts

/** Artifact identity and metadata used by the library. Content is loaded only when opened. */
data class ArtifactSummary(
    val id: String,
    val kind: ArtifactKind,
    val title: String,
    val revision: Long,
    val updatedAtSeconds: Long,
    /** The format of a [ArtifactKind.Text] artifact, null for the editor kinds. */
    val format: ArtifactFormat? = null,
)

/** The durable record. [payloadJson] is decoded into typed editor state at this boundary. */
data class ArtifactRecord(
    val id: String,
    val kind: ArtifactKind,
    val title: String,
    val description: String,
    val sourceProjectId: String?,
    val sourceSessionId: String?,
    val revision: Long,
    val createdAtSeconds: Long,
    val updatedAtSeconds: Long,
    val payloadJson: String,
)

data class ArtifactTemplate(
    val id: String,
    val version: Int,
    val kind: ArtifactKind,
    val title: String,
    val description: String,
    val payloadJson: String,
)

/**
 * What an artifact is. The first five are the hand-edited editors. [Text] is an artifact the agent
 * made, with one text body per version and a [ArtifactFormat].
 */
enum class ArtifactKind { Docs, Slides, Sheets, Design, Data, Text }

/** The kinds that have an editor. [ArtifactKind.Text] opens in the viewer instead. */
val EDITOR_KINDS: List<ArtifactKind> = ArtifactKind.entries.filter { it != ArtifactKind.Text }

enum class ArtifactExportFormat(
    val mimeType: String,
    val extension: String,
) {
    Markdown("text/markdown", "md"),
    Pdf("application/pdf", "pdf"),
    Csv("text/csv", "csv"),
    Xlsx("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx"),
    Svg("image/svg+xml", "svg"),
    Png("image/png", "png"),
    Json("application/json", "json"),
}

/** Rust-backed artifact operations. Mutations return the saved revision for conflict detection. */
interface ArtifactGateway {
    suspend fun list(
        query: String? = null,
        kind: ArtifactKind? = null,
    ): List<ArtifactSummary>

    suspend fun get(id: String): ArtifactRecord

    suspend fun create(
        kind: ArtifactKind,
        title: String,
        payloadJson: String,
        sourceProjectId: String? = null,
        sourceSessionId: String? = null,
    ): ArtifactRecord

    suspend fun save(
        id: String,
        expectedRevision: Long,
        title: String,
        payloadJson: String,
    ): ArtifactRecord

    suspend fun duplicate(id: String): ArtifactRecord

    /**
     * Gives the artifact a new title. A text artifact keeps its version, and an artifact saved
     * before agent-made artifacts saves a new revision.
     */
    suspend fun rename(
        id: String,
        title: String,
    )

    suspend fun delete(id: String)

    suspend fun templates(): List<ArtifactTemplate>

    suspend fun createFromTemplate(templateId: String): ArtifactRecord

    suspend fun export(
        id: String,
        format: ArtifactExportFormat,
        sheetIndex: Int? = null,
    ): ByteArray

    /** Returns a JSON grid with evaluated values or cell-level errors. */
    suspend fun evaluateSheet(
        id: String,
        sheetIndex: Int,
    ): String

    /** Applies the core's bounded read-only filter to a saved data artifact. */
    suspend fun filterData(
        id: String,
        query: String,
        limit: Int,
    ): String
}
