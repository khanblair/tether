package app.tether.session

import android.content.Context
import android.net.Uri
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import app.tether.R
import app.tether.design.tokens.TetherSpace
import app.tether.session.compose.MentionChips
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// What the person has picked for the next message, apart from Composer.kt, which holds the state:
// the notices, the image rows and pickers, and the file picker.

internal const val MAX_IMAGES = 4

/** A short line under the composer when the camera or a picked file cannot be used. */
@Composable
internal fun ComposerNotices(
    cameraUnavailable: Boolean,
    imageUnsupported: Boolean,
    fileNotice: FileNotice? = null,
) {
    val modifier = Modifier.padding(horizontal = TetherSpace.space3)
    if (cameraUnavailable) {
        Text(stringResource(R.string.compose_camera_unavailable), modifier = modifier)
    }
    if (imageUnsupported) {
        Text(stringResource(R.string.composer_image_unsupported), modifier = modifier)
    }
    if (fileNotice != null) {
        Text(fileNoticeText(fileNotice), modifier = modifier)
    }
}

@Composable
private fun fileNoticeText(notice: FileNotice): String =
    when (notice.refusal) {
        FileRefusal.TOO_LARGE -> stringResource(R.string.composer_file_too_large, notice.name)
        FileRefusal.NOT_TEXT -> stringResource(R.string.composer_file_not_text, notice.name)
        FileRefusal.UNREADABLE -> stringResource(R.string.composer_file_unreadable, notice.name)
        FileRefusal.TOO_MANY ->
            pluralStringResource(R.plurals.composer_file_too_many, MAX_FILES, MAX_FILES)
    }

/** Shows the staged row only while an image is picked. */
@Composable
internal fun StagedImageSlot(
    images: List<String>,
    onRemove: (String) -> Unit,
) {
    if (images.isNotEmpty()) StagedImageRow(images = images, onRemove = onRemove)
}

/** Says an image is picked and offers to remove it. */
@Composable
internal fun StagedImageRow(
    images: List<String>,
    onRemove: (String) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space2)) {
        val imageLabel = stringResource(R.string.composer_image_selected)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(imageLabel)
            Text(pluralStringResource(R.plurals.composer_image_count, images.size, images.size))
        }
        images.forEach { uri ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                LocalImageThumbnail(uri = uri.toUri(), contentDescription = imageLabel)
                TextButton(onClick = { onRemove(uri) }) {
                    Text(stringResource(R.string.composer_image_remove))
                }
            }
        }
    }
}

/** Opens the system picker for images. [onPicked] gets only image URIs. */
@Composable
internal fun rememberImagePicker(
    onPicked: (List<String>) -> Unit,
): ManagedActivityResultLauncher<String, List<Uri>> {
    val context = LocalContext.current
    return rememberLauncherForActivityResult(
        ActivityResultContracts.GetMultipleContents(),
    ) { uris ->
        val picked =
            uris
                .filter { isImageType(context.contentResolver.getType(it).orEmpty()) }
                .map(Uri::toString)
        if (picked.isNotEmpty()) onPicked(picked)
    }
}

/**
 * The files picked for the next message. They are kept as saved text so a rotation keeps them.
 * [notice] says why the last pick or send refused a file. [busy] is true while the files are read
 * for a send, so a second tap on Send cannot send twice.
 */
internal class StagedFiles(
    private val saved: MutableState<List<String>>,
    private val scope: CoroutineScope,
    private val context: Context,
) {
    var notice by mutableStateOf<FileNotice?>(null)
        private set
    var busy by mutableStateOf(false)
        private set

    val files: List<StagedFile> get() = saved.value.mapNotNull(::decodeStagedFile)

    /** Reads the picked [uris] off the main thread and stages the ones that are text. */
    fun add(uris: List<Uri>) {
        scope.launch {
            val pick = withContext(Dispatchers.IO) { context.stagePicked(uris, files) }
            saved.value = pick.staged.map(StagedFile::encode)
            notice = pick.notice
        }
    }

    /** True while Send must wait: [blocked] by the screen, or the files are being read. */
    fun holdsSend(blocked: Boolean): Boolean = blocked || busy

    fun remove(name: String) {
        saved.value = saved.value.filterNot { decodeStagedFile(it)?.name == name }
        notice = null
    }

    fun clear() {
        saved.value = emptyList()
        notice = null
    }

    /**
     * Gives [onReady] the message with its files added. With no files it runs at once. When a file
     * can no longer be read, [notice] says so and [onReady] does not run.
     */
    fun attach(
        input: String,
        onReady: (String) -> Unit,
    ) {
        val staged = files
        if (staged.isEmpty()) {
            onReady(input)
            return
        }
        busy = true
        scope.launch {
            val (read, refused) = withContext(Dispatchers.IO) { context.readStaged(staged) }
            busy = false
            notice = refused
            if (refused == null) onReady(messageWithFiles(input, read))
        }
    }
}

/** The attached files as removable chips above the field. Nothing shows while none is staged. */
@Composable
internal fun StagedFileChips(files: StagedFiles) {
    if (files.files.isEmpty()) return
    MentionChips(
        paths = files.files.map { it.name },
        onRemove = files::remove,
        modifier = Modifier.padding(horizontal = TetherSpace.space2),
    )
}

@Composable
internal fun rememberStagedFiles(): StagedFiles {
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    val saved = rememberSaveable { mutableStateOf(emptyList<String>()) }
    return remember(context, scope) { StagedFiles(saved, scope, context) }
}

/**
 * Opens the system document picker. It offers every file, because many code files have no text
 * type; [stagePicked] reads each one and refuses what is not text. The returned function opens it.
 */
@Composable
internal fun rememberFilePicker(onPicked: (List<Uri>) -> Unit): () -> Unit {
    val launcher =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            if (uris.isNotEmpty()) onPicked(uris)
        }
    return { launcher.launch(arrayOf("*/*")) }
}

internal fun imageDraft(uri: Uri): ImageDraft = ImageDraft(uri, imageMediaType(uri))

private fun imageMediaType(uri: Uri): String =
    when (uri.path?.substringAfterLast('.', "")?.lowercase()) {
        "jpg", "jpeg" -> "image/jpeg"
        "webp" -> "image/webp"
        "gif" -> "image/gif"
        else -> "image/png"
    }
