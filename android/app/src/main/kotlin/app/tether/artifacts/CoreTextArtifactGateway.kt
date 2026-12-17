package app.tether.artifacts

import app.tether.core.generated.ArtifactFormatView
import app.tether.core.generated.ArtifactRuntime
import app.tether.core.generated.ArtifactRuntimeException
import app.tether.core.generated.TextArtifactView
import app.tether.core.generated.TextVersionView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Reads and saves agent-made text artifacts through the Rust library. [root] is the same
 * app-private folder as [CoreArtifactGateway], so the app and the agent share one library. Every
 * blocking call runs on the IO dispatcher.
 */
class CoreTextArtifactGateway(
    root: String,
) : TextArtifactGateway {
    private val runtime by lazy { ArtifactRuntime(root) }

    override suspend fun create(
        title: String,
        format: ArtifactFormat,
        text: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): TextArtifact =
        withContext(Dispatchers.IO) {
            runtime
                .createText(
                    title,
                    format.toView(),
                    null,
                    text,
                    sourceProjectId,
                    sourceSessionId,
                    YOU,
                ).toText()
        }

    override suspend fun get(id: String): TextArtifact =
        withContext(Dispatchers.IO) { runtime.getText(id).toText() }

    override suspend fun save(
        id: String,
        expectedVersion: Long,
        text: String,
    ): TextSaveResult =
        withContext(Dispatchers.IO) {
            saved(id) { runtime.saveText(id, expectedVersion.toULong(), text, YOU, null) }
        }

    override suspend fun versions(id: String): List<TextVersion> =
        withContext(Dispatchers.IO) { runtime.textVersions(id).map(TextVersionView::toVersion) }

    override suspend fun version(
        id: String,
        number: Long,
    ): TextArtifact =
        withContext(Dispatchers.IO) { runtime.getTextVersion(id, number.toULong()).toText() }

    override suspend fun restore(
        id: String,
        number: Long,
        expectedVersion: Long,
    ): TextSaveResult =
        withContext(Dispatchers.IO) {
            saved(
                id,
            ) { runtime.restoreTextVersion(id, number.toULong(), expectedVersion.toULong()) }
        }

    override suspend fun exportBody(
        title: String,
        format: ArtifactFormat,
        text: String,
        extension: String,
    ): ByteArray =
        withContext(Dispatchers.IO) { runtime.exportBody(title, format.toView(), text, extension) }

    /**
     * Runs [save]. A version saved meanwhile is a conflict that carries the newest version. A body
     * that does not fit its format is refused, and the core's reason is the message.
     */
    private fun saved(
        id: String,
        save: () -> TextArtifactView,
    ): TextSaveResult =
        try {
            TextSaveResult.Saved(save().toText())
        } catch (_: ArtifactRuntimeException.Conflict) {
            TextSaveResult.Conflict(runtime.getText(id).toText())
        } catch (refusal: ArtifactRuntimeException.Invalid) {
            TextSaveResult.Refused(refusal.reason)
        }

    private companion object {
        /** The author name the core records for a hand edit. */
        const val YOU = "you"
    }
}

private fun TextArtifactView.toText(): TextArtifact =
    TextArtifact(
        id = id,
        title = title,
        format = format.toFormat(),
        language = language,
        text = text,
        version = version.toLong(),
        createdAtSeconds = createdAt.toLong(),
        updatedAtSeconds = updatedAt.toLong(),
        sourceProjectId = sourceProjectId,
        sourceSessionId = sourceSessionId,
    )

private fun TextVersionView.toVersion(): TextVersion =
    TextVersion(
        number = number.toLong(),
        author = author.toAuthor(),
        note = note,
        savedAtSeconds = savedAt.toLong(),
        bytes = bytes.toLong(),
    )

private fun ArtifactFormatView.toFormat(): ArtifactFormat =
    when (this) {
        ArtifactFormatView.DOCUMENT -> ArtifactFormat.Document
        ArtifactFormatView.SLIDES -> ArtifactFormat.Slides
        ArtifactFormatView.WEB_PAGE -> ArtifactFormat.WebPage
        ArtifactFormatView.IMAGE -> ArtifactFormat.Image
        ArtifactFormatView.CODE -> ArtifactFormat.Code
        ArtifactFormatView.TABLE -> ArtifactFormat.Table
    }

private fun ArtifactFormat.toView(): ArtifactFormatView =
    when (this) {
        ArtifactFormat.Document -> ArtifactFormatView.DOCUMENT
        ArtifactFormat.Slides -> ArtifactFormatView.SLIDES
        ArtifactFormat.WebPage -> ArtifactFormatView.WEB_PAGE
        ArtifactFormat.Image -> ArtifactFormatView.IMAGE
        ArtifactFormat.Code -> ArtifactFormatView.CODE
        ArtifactFormat.Table -> ArtifactFormatView.TABLE
    }

/** An empty author is a version saved by the person before authors were recorded. */
private fun String.toAuthor(): TextAuthor =
    when (this) {
        "agent" -> TextAuthor.Agent
        "restore" -> TextAuthor.Restore
        else -> TextAuthor.You
    }

/** The format of a saved summary row, or null for an editor kind. */
internal fun ArtifactFormatView?.toFormatOrNull(): ArtifactFormat? = this?.toFormat()
