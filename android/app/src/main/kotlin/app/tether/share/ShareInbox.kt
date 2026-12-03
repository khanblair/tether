package app.tether.share

import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.IntentCompat
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.io.InputStream

/** One shared file. Its content is opened only when the selected project is known. */
data class SharedAttachment(
    val name: String,
    val mimeType: String,
    val sizeBytes: Long,
    val open: () -> InputStream,
)

/** One pending share from Android's share sheet. */
data class SharedText(
    val value: String,
    val projectId: String? = null,
    val attachments: List<SharedAttachment> = emptyList(),
)

/** Keeps an incoming share until the user picks a project. */
class ShareInbox(
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + io),
) {
    private val pendingValue = kotlinx.coroutines.flow.MutableStateFlow<SharedText?>(null)
    val pending: kotlinx.coroutines.flow.StateFlow<SharedText?> = pendingValue

    /** Accepts text and file shares. ContentResolver work runs on [io]. */
    fun accept(
        intent: Intent?,
        resolver: ContentResolver? = null,
    ) {
        if (intent == null ||
            intent.action !in setOf(Intent.ACTION_SEND, Intent.ACTION_SEND_MULTIPLE)
        ) {
            return
        }
        val text =
            intent
                .getCharSequenceExtra(Intent.EXTRA_TEXT)
                ?.toString()
                .orEmpty()
                .trim()
        val uris = sharedUris(intent)
        if (uris.isEmpty()) {
            acceptText(text)
            return
        }
        resolver?.let { contentResolver ->
            scope.launch {
                val attachments = uris.mapNotNull { uri -> readAttachment(contentResolver, uri) }
                if (text.isNotEmpty() || attachments.isNotEmpty()) {
                    pendingValue.value =
                        SharedText(text.take(MAX_SHARED_TEXT), attachments = attachments)
                }
            }
        }
    }

    internal fun acceptText(value: String?) {
        val text = value?.trim().orEmpty()
        if (text.isNotEmpty()) pendingValue.value = SharedText(text.take(MAX_SHARED_TEXT))
    }

    fun chooseProject(id: String) {
        pendingValue.value = pendingValue.value?.copy(projectId = id)
    }

    fun clear() {
        pendingValue.value = null
    }

    private fun sharedUris(intent: Intent): List<Uri> =
        if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
            IntentCompat
                .getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
                .orEmpty()
        } else {
            listOfNotNull(
                IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java),
            )
        }

    private fun readAttachment(
        resolver: ContentResolver,
        uri: Uri,
    ): SharedAttachment? {
        val name =
            resolver
                .query(
                    uri,
                    arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                    null,
                    null,
                    null,
                )?.use { cursor ->
                    if (!cursor.moveToFirst()) return@use null
                    val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                    val displayName = if (nameIndex >= 0) cursor.getString(nameIndex) else null
                    val size =
                        if (sizeIndex >= 0 &&
                            !cursor.isNull(sizeIndex)
                        ) {
                            cursor.getLong(sizeIndex)
                        } else {
                            -1L
                        }
                    displayName to size
                } ?: (uri.lastPathSegment.orEmpty() to -1L)
        return SharedAttachment(
            name = name.first.orEmpty().ifBlank { "shared-file" },
            mimeType = resolver.getType(uri).orEmpty(),
            sizeBytes = name.second,
            open = { resolver.openInputStream(uri) ?: error("Shared file is unavailable") },
        )
    }

    companion object {
        private const val MAX_SHARED_TEXT = 32_768
    }
}
