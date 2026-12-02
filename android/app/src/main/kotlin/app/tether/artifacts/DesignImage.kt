package app.tether.artifacts

import android.content.Context
import android.net.Uri
import android.util.Base64
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.InputStream

/**
 * Opens the system picker for png, jpeg, or webp. The picked image is embedded as a data URI
 * and added to the design; [onSelect] receives the new element's index.
 */
@Composable
internal fun rememberDesignImagePicker(
    content: DesignContent,
    onChange: (ArtifactContent) -> Unit,
    onSelect: (Int) -> Unit,
): ManagedActivityResultLauncher<String, Uri?> {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    return rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            scope.launch {
                val source =
                    withContext(Dispatchers.IO) {
                        runCatching { readImageDataUri(context, uri) }.getOrNull()
                    }
                if (source != null) {
                    val index = addDesignElement(content, imageElement(source), onChange)
                    onSelect(index)
                }
            }
        }
    }
}

private fun imageElement(source: String): DesignElementData =
    DesignElementData(
        kind = "image",
        x = 40f,
        y = 40f,
        width = 240f,
        height = 160f,
        source = source,
    )

private fun readImageDataUri(
    context: Context,
    uri: Uri,
): String {
    val mime = imageMimeType(context, uri)
    val bytes =
        context.contentResolver.openInputStream(uri)?.use(::copyBounded)
            ?: error("Image unavailable")
    return "data:$mime;base64,${Base64.encodeToString(bytes, Base64.NO_WRAP)}"
}

private fun imageMimeType(
    context: Context,
    uri: Uri,
): String =
    context.contentResolver
        .getType(uri)
        .orEmpty()
        .takeIf { it in SUPPORTED_IMAGE_TYPES }
        ?: error("Unsupported image format")

private fun copyBounded(stream: InputStream): ByteArray {
    val output = ByteArrayOutputStream()
    val buffer = ByteArray(COPY_BUFFER_BYTES)
    while (true) {
        val count = stream.read(buffer)
        if (count < 0) break
        if (output.size() + count > MAX_IMAGE_BYTES) error("Image too large")
        output.write(buffer, 0, count)
    }
    return output.toByteArray()
}

private val SUPPORTED_IMAGE_TYPES = setOf("image/png", "image/jpeg", "image/webp")
private const val COPY_BUFFER_BYTES = 8192
private const val MAX_IMAGE_BYTES = 3 * 1024 * 1024
