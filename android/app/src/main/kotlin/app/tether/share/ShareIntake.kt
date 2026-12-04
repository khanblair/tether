package app.tether.share

import app.tether.session.StartResult
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream

const val MAX_SHARED_FILE_BYTES = 10L * 1024L * 1024L

/** Copies one share into the selected project. */
interface ShareFileStore {
    fun copyIntoInbox(
        projectId: String,
        name: String,
        open: () -> InputStream,
    ): String
}

/** Raised when a provider reports an unknown size but streams over the share limit. */
class OversizedShareException(
    val name: String,
) : IllegalArgumentException()

/** The result needed to open the real session route. */
sealed interface ShareIntakeResult {
    data class Started(
        val sessionId: String,
        val draft: String,
        val imagePath: String?,
    ) : ShareIntakeResult

    data class TooLarge(
        val name: String,
    ) : ShareIntakeResult

    data object Failed : ShareIntakeResult
}

/** Creates a session and stages shared files in order. */
class ShareIntake(
    private val startSession: (String) -> StartResult,
    private val files: ShareFileStore,
) {
    fun start(
        share: SharedText,
        projectId: String,
    ): ShareIntakeResult = start(share, projectId, "")

    fun start(
        share: SharedText,
        projectId: String,
        attachmentHeader: String,
    ): ShareIntakeResult {
        val tooLarge = share.attachments.firstOrNull { it.sizeBytes > MAX_SHARED_FILE_BYTES }
        val result =
            tooLarge?.let { ShareIntakeResult.TooLarge(it.name) }
                ?: (startSession(projectId) as? StartResult.Started)?.let { started ->
                    when (val copied = copyAttachments(share, projectId)) {
                        is AttachmentCopyResult.Success -> {
                            val draft =
                                shareDraft(
                                    share.value,
                                    copied.paths.map { it.first.name to it.second },
                                    attachmentHeader,
                                )
                            val imagePath =
                                copied.paths
                                    .firstOrNull {
                                        it.first.mimeType.startsWith("image/")
                                    }?.second
                            ShareIntakeResult.Started(started.sessionId, draft, imagePath)
                        }
                        is AttachmentCopyResult.TooLarge ->
                            ShareIntakeResult.TooLarge(copied.name)
                        AttachmentCopyResult.Failed -> ShareIntakeResult.Failed
                    }
                }
                ?: ShareIntakeResult.Failed
        return result
    }

    private fun copyAttachments(
        share: SharedText,
        projectId: String,
    ): AttachmentCopyResult =
        runCatching {
            share.attachments.map { attachment ->
                attachment to files.copyIntoInbox(projectId, attachment.name, attachment.open)
            }
        }.fold(
            onSuccess = { paths -> AttachmentCopyResult.Success(paths) },
            onFailure = { error ->
                if (error is OversizedShareException) {
                    AttachmentCopyResult.TooLarge(error.name)
                } else {
                    AttachmentCopyResult.Failed
                }
            },
        )
}

private sealed interface AttachmentCopyResult {
    data class Success(
        val paths: List<Pair<SharedAttachment, String>>,
    ) : AttachmentCopyResult

    data class TooLarge(
        val name: String,
    ) : AttachmentCopyResult

    data object Failed : AttachmentCopyResult
}

/** The private workspace copy used by the Android flow. */
class LocalShareFileStore(
    private val projectDirectory: (String) -> File,
) : ShareFileStore {
    override fun copyIntoInbox(
        projectId: String,
        name: String,
        open: () -> InputStream,
    ): String {
        val inbox = projectDirectory(projectId).resolve("inbox").apply(File::mkdirs)
        val safeName =
            name
                .substringAfterLast(
                    '/',
                ).substringAfterLast('\\')
                .ifBlank { "shared-file" }
        val destination = inbox.resolve(safeName)
        try {
            copyAttachment(destination, safeName, open)
        } catch (error: OversizedShareException) {
            destination.delete()
            throw error
        }
        return destination.absolutePath
    }
}

private fun copyAttachment(
    destination: File,
    safeName: String,
    open: () -> InputStream,
) {
    open().use { input ->
        FileOutputStream(destination).use { output ->
            copyBytes(input, output, safeName)
        }
    }
}

private fun copyBytes(
    input: InputStream,
    output: FileOutputStream,
    safeName: String,
) {
    val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
    var copied = 0L
    while (true) {
        val read = input.read(buffer)
        if (read < 0) break
        copied += read
        if (copied > MAX_SHARED_FILE_BYTES) {
            throw OversizedShareException(safeName)
        }
        output.write(buffer, 0, read)
    }
}

private fun shareDraft(
    text: String,
    files: List<Pair<String, String>>,
    attachmentHeader: String,
): String =
    buildString {
        append(text)
        if (files.isNotEmpty()) {
            if (isNotEmpty()) append("\n\n")
            if (attachmentHeader.isNotBlank()) {
                append(attachmentHeader)
                append(':')
                append('\n')
            }
            files.forEach { (name, path) -> append("- $name: $path\n") }
        }
    }.trim()
