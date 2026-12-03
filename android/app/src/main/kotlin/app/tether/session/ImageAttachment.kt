package app.tether.session

import android.content.Context
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.AlertDialog
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A local image thumbnail that opens a larger preview when tapped. */
@Composable
internal fun LocalImageThumbnail(
    uri: Uri,
    contentDescription: String,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val bitmap by
        produceState<ImageBitmap?>(initialValue = null, uri) {
            value = withContext(Dispatchers.IO) { decodeImage(context, uri) }
        }
    ImagePreview(bitmap, contentDescription, modifier)
}

@Composable
private fun ImagePreview(
    bitmap: ImageBitmap?,
    contentDescription: String,
    modifier: Modifier,
) {
    var previewOpen by remember { mutableStateOf(false) }
    Box(
        modifier =
            modifier
                .size(TetherSize.icon * THUMBNAIL_MULTIPLIER)
                .clickable(enabled = bitmap != null) { previewOpen = true },
    ) {
        bitmap?.let {
            Image(
                bitmap = it,
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
    if (previewOpen && bitmap != null) {
        AlertDialog(
            onDismissRequest = { previewOpen = false },
            confirmButton = {},
            text = {
                Image(
                    bitmap = bitmap,
                    contentDescription = contentDescription,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize().padding(TetherSpace.space4),
                )
            },
        )
    }
}

private fun decodeImage(
    context: Context,
    uri: Uri,
): ImageBitmap? =
    runCatching {
        context.contentResolver
            .openInputStream(
                uri,
            )?.use(BitmapFactory::decodeStream)
            ?.asImageBitmap()
    }.getOrNull()

private const val THUMBNAIL_MULTIPLIER = 3
