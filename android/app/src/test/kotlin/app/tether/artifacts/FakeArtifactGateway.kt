package app.tether.artifacts

import kotlinx.coroutines.CompletableDeferred

/**
 * An artifact gateway in memory for the view model tests. Set [failure] to make list, get,
 * duplicate and delete throw, [saveFailure] to make save throw, and [saveGate] to hold a save
 * until the test completes it. Every call is counted by name in [calls]. [formats] gives the
 * format of each agent-made (Text) record by id; list returns it on the summary.
 */
class FakeArtifactGateway(
    val records: MutableList<ArtifactRecord> = mutableListOf(),
    var templateList: List<ArtifactTemplate> = emptyList(),
) : ArtifactGateway {
    var failure: Throwable? = null
    var saveFailure: Throwable? = null
    var saveGate: CompletableDeferred<Unit>? = null
    val calls = mutableListOf<String>()
    val formats = mutableMapOf<String, ArtifactFormat>()
    private var nextId = 1

    private fun fail(name: String) {
        calls += name
        failure?.let { throw it }
    }

    override suspend fun list(
        query: String?,
        kind: ArtifactKind?,
    ): List<ArtifactSummary> {
        fail("list")
        return records
            .filter { record ->
                (query == null || record.title.contains(query, ignoreCase = true)) &&
                    (kind == null || record.kind == kind)
            }.map { it.asSummary(formats[it.id]) }
    }

    override suspend fun get(id: String): ArtifactRecord {
        fail("get")
        return records.first { it.id == id }
    }

    override suspend fun create(
        kind: ArtifactKind,
        title: String,
        payloadJson: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): ArtifactRecord {
        calls += "create"
        return add(kind, title, payloadJson)
    }

    override suspend fun save(
        id: String,
        expectedRevision: Long,
        title: String,
        payloadJson: String,
    ): ArtifactRecord {
        calls += "save"
        saveGate?.await()
        saveFailure?.let { throw it }
        val index = records.indexOfFirst { it.id == id }
        val current = records[index]
        check(current.revision == expectedRevision) { "revision conflict" }
        val saved =
            current.copy(
                title = title,
                payloadJson = payloadJson,
                revision = current.revision + 1,
                updatedAtSeconds = current.updatedAtSeconds + 1,
            )
        records[index] = saved
        return saved
    }

    override suspend fun duplicate(id: String): ArtifactRecord {
        fail("duplicate")
        val source = records.first { it.id == id }
        return add(source.kind, "${source.title} copy", source.payloadJson)
    }

    override suspend fun rename(
        id: String,
        title: String,
    ) {
        calls += "rename"
        saveFailure?.let { throw it }
        val index = records.indexOfFirst { it.id == id }
        records[index] = records[index].copy(title = title)
    }

    override suspend fun delete(id: String) {
        fail("delete")
        records.removeAll { it.id == id }
    }

    override suspend fun templates(): List<ArtifactTemplate> {
        calls += "templates"
        return templateList
    }

    override suspend fun createFromTemplate(templateId: String): ArtifactRecord {
        calls += "createFromTemplate"
        val template = templateList.first { it.id == templateId }
        return add(template.kind, template.title, template.payloadJson)
    }

    override suspend fun export(
        id: String,
        format: ArtifactExportFormat,
        sheetIndex: Int?,
    ): ByteArray = error("export is not used in these tests")

    override suspend fun evaluateSheet(
        id: String,
        sheetIndex: Int,
    ): String = error("evaluateSheet is not used in these tests")

    override suspend fun filterData(
        id: String,
        query: String,
        limit: Int,
    ): String = error("filterData is not used in these tests")

    private fun add(
        kind: ArtifactKind,
        title: String,
        payloadJson: String,
    ): ArtifactRecord {
        val record =
            ArtifactRecord(
                id = "art-${nextId++}",
                kind = kind,
                title = title,
                description = "",
                sourceProjectId = null,
                sourceSessionId = null,
                revision = 1L,
                createdAtSeconds = 0L,
                updatedAtSeconds = 0L,
                payloadJson = payloadJson,
            )
        records += record
        return record
    }
}

/** A summary view of a record, as the library list receives it. */
fun ArtifactRecord.asSummary(format: ArtifactFormat? = null): ArtifactSummary =
    ArtifactSummary(
        id = id,
        kind = kind,
        title = title,
        revision = revision,
        updatedAtSeconds = updatedAtSeconds,
        format = format,
    )
