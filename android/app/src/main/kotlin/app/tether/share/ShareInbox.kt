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
    private val ownPackage: String = "",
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

    /** The shared files. Only a `content://` URI of another app is read, see [isShareableUri]. */
    private fun sharedUris(intent: Intent): List<Uri> =
        allSharedUris(intent).filter { isShareableUri(it.scheme, it.authority, ownPackage) }

    private fun allSharedUris(intent: Intent): List<Uri> =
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

/**
 * True when a restored activity must take the share from its intent again: a share was waiting for
 * a project when the activity state was saved, and the inbox of this process holds none. That is a
 * new process after Android ended the old one. A rotation keeps the inbox, so it does not retake.
 */
internal fun shouldRetakeShare(
    wasPending: Boolean,
    hasPending: Boolean,
): Boolean = wasPending && !hasPending

/**
 * True when a shared file may be read: it is a `content://` URI, and its provider is not this app's
 * own. A `file://` URI would open any file this app's user id can read, and one of this app's own
 * providers would hand back its own private files, so neither is read from a share.
 */
internal fun isShareableUri(
    scheme: String?,
    authority: String?,
    ownPackage: String,
): Boolean {
    if (!"content".equals(scheme, ignoreCase = true)) return false
    val provider = authority.orEmpty().lowercase()
    val own = ownPackage.lowercase()
    return own.isEmpty() || (provider != own && !provider.startsWith("$own."))
}
