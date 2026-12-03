package app.tether.session

import android.content.Context
import android.net.Uri
import app.tether.R
import app.tether.core.generated.ImageInput
import app.tether.core.generated.SessionRuntimeException

/** A picked image stays local until the core has a blob reference to send. */
data class ImageDraft(
    val uri: Uri,
    val mediaType: String,
)

/** Only image MIME types can enter the attachment tray. */
internal fun isImageType(mediaType: String): Boolean =
    mediaType == "image/gif" ||
        mediaType == "image/jpeg" ||
        mediaType == "image/png" ||
        mediaType == "image/webp"

/** Reads staged images. Call this only from a background dispatcher. */
internal fun Context.readImageInputs(drafts: List<ImageDraft>): List<ImageInput> =
    drafts.map { draft ->
        val mediaType = contentResolver.getType(draft.uri) ?: draft.mediaType
        val bytes =
            contentResolver.openInputStream(draft.uri)?.use { it.readBytes() }
                ?: throw SessionRuntimeException.AttachmentUnavailable()
        ImageInput(mediaType, bytes)
    }

/** Maps typed image-send failures to the user-facing reason shown by the composer. */
internal fun imageSendFailureRes(error: Throwable): Int? =
    when (error) {
        is SessionRuntimeException.TooManyImages -> R.string.composer_image_too_many
        is SessionRuntimeException.ImageTooLarge -> R.string.composer_image_too_large
        is SessionRuntimeException.UnsupportedImageType -> R.string.composer_image_type_not_allowed
        is SessionRuntimeException.ImagesNotSupported -> R.string.composer_image_unsupported
        is SessionRuntimeException.AttachmentUnavailable -> R.string.composer_image_unavailable
        else -> null
    }
