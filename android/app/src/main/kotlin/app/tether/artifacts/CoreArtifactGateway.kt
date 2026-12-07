package app.tether.artifacts

import app.tether.core.generated.ArtifactRuntime
import app.tether.core.generated.ArtifactSummaryView
import app.tether.core.generated.ArtifactTemplateView
import app.tether.core.generated.ArtifactView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Keeps all blocking Rust calls on an IO dispatcher. [root] is an app-private directory. */
class CoreArtifactGateway(
    root: String,
) : ArtifactGateway {
    private val runtime by lazy { ArtifactRuntime(root) }

    override suspend fun list(
        query: String?,
        kind: ArtifactKind?,
    ): List<ArtifactSummary> =
        withContext(Dispatchers.IO) {
            runtime.list(query, kind?.rustName()).map(ArtifactSummaryView::toSummary)
        }

    override suspend fun get(id: String): ArtifactRecord =
        withContext(Dispatchers.IO) {
            runtime.get(id).toRecord()
        }

    override suspend fun create(
        kind: ArtifactKind,
        title: String,
        payloadJson: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): ArtifactRecord =
        withContext(Dispatchers.IO) {
            runtime
                .create(
                    kind.rustName(),
                    title,
                    payloadJson,
                    sourceProjectId,
                    sourceSessionId,
                ).toRecord()
        }

    override suspend fun save(
        id: String,
        expectedRevision: Long,
        title: String,
        payloadJson: String,
    ): ArtifactRecord =
        withContext(Dispatchers.IO) {
            runtime.save(id, expectedRevision.toULong(), title, payloadJson).toRecord()
        }

    override suspend fun duplicate(id: String): ArtifactRecord =
        withContext(Dispatchers.IO) {
            runtime.duplicate(id).toRecord()
        }

    override suspend fun rename(
        id: String,
        title: String,
    ): Unit =
        withContext(Dispatchers.IO) {
            val record = runtime.get(id)
            if (kindFromRust(record.kind) == ArtifactKind.Text) {
                runtime.renameText(id, record.revision, title)
            } else {
                runtime.save(id, record.revision, title, record.payloadJson)
            }
        }

    override suspend fun delete(id: String): Unit =
        withContext(Dispatchers.IO) {
            runtime.delete(id)
        }

    override suspend fun templates(): List<ArtifactTemplate> =
        withContext(Dispatchers.IO) {
            runtime.templates().map(ArtifactTemplateView::toTemplate)
        }

    override suspend fun createFromTemplate(templateId: String): ArtifactRecord =
        withContext(Dispatchers.IO) {
            runtime.createFromTemplate(templateId).toRecord()
        }

    override suspend fun export(
        id: String,
        format: ArtifactExportFormat,
        sheetIndex: Int?,
    ): ByteArray =
        withContext(Dispatchers.IO) {
            val saved =
                if (format == ArtifactExportFormat.Png ||
                    format == ArtifactExportFormat.Pdf
                ) {
                    runtime.get(id)
                } else {
                    null
                }
            when {
                format == ArtifactExportFormat.Png ->
                    renderArtifactPng(
                        requireNotNull(saved).payloadJson,
                    )
                format == ArtifactExportFormat.Pdf && saved?.kind == "slides" ->
                    renderSlideDeckPdf(
                        saved.payloadJson,
                    )
                format == ArtifactExportFormat.Csv && sheetIndex != null ->
                    runtime.exportCsvSheet(
                        id,
                        sheetIndex.toUInt(),
                    )
                else -> runtime.export(id, format.name.lowercase())
            }
        }

    override suspend fun evaluateSheet(
        id: String,
        sheetIndex: Int,
    ): String =
        withContext(Dispatchers.IO) {
            runtime.evaluateSheet(id, sheetIndex.toUInt())
        }

    override suspend fun filterData(
        id: String,
        query: String,
        limit: Int,
    ): String =
        withContext(Dispatchers.IO) {
            runtime.filterData(id, query, limit.toUInt())
        }
}

private fun ArtifactKind.rustName(): String = name.lowercase()

private fun kindFromRust(name: String): ArtifactKind =
    ArtifactKind.entries.first { it.name.equals(name, ignoreCase = true) }

private fun ArtifactSummaryView.toSummary(): ArtifactSummary =
    ArtifactSummary(
        id = id,
        kind = kindFromRust(kind),
        title = title,
        revision = revision.toLong(),
        updatedAtSeconds = updatedAtSeconds.toLong(),
        format = format.toFormatOrNull(),
    )

private fun ArtifactView.toRecord(): ArtifactRecord =
    ArtifactRecord(
        id = id,
        kind = kindFromRust(kind),
        title = title,
        description = description,
        sourceProjectId = sourceProjectId,
        sourceSessionId = sourceSessionId,
        revision = revision.toLong(),
        createdAtSeconds = createdAtSeconds.toLong(),
        updatedAtSeconds = updatedAtSeconds.toLong(),
        payloadJson = payloadJson,
    )

private fun ArtifactTemplateView.toTemplate(): ArtifactTemplate =
    ArtifactTemplate(
        id = id,
        version = version.toInt(),
        kind = kindFromRust(kind),
        title = title,
        description = description,
        payloadJson = payloadJson,
    )
