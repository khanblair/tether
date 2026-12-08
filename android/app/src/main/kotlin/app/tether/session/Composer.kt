package app.tether.session

import android.net.Uri
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.core.net.toUri
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRatio
import app.tether.design.tokens.TetherSpace
import app.tether.greeting.Suggestion
import app.tether.session.compose.ComposeAssistDeps
import app.tether.session.compose.ComposeAssistPanel
import app.tether.session.compose.textAtEnd
import app.tether.session.compose.toFieldValue
import app.tether.session.voice.rememberVoiceSheet
import java.io.File

/**
 * The session input, one line like the Claude app: plus, field, voice, and send. The field grows
 * with text, capped at 40% of the display height. While [sendBlocked] is true, Send is off: a
 * message cannot go out while an approval waits. The plus sheet holds photo, file, mention and
 * command entries. [supportsImages] turns image input on. [inSession] false is Home, where no
 * session exists yet, so the plus sheet and the hint offer only what works there. [hintRes]
 * replaces the hint that [inSession] gives, when a screen needs its own. The mode and the model
 * are changed in the session menu, so this composer has no chips. A new [suggestion] puts its
 * text in the field and leaves everything else, such as staged photos, as it was.
 */
@Composable
fun Composer(
    running: Boolean,
    onSend: (String) -> Unit,
    onSendImages: ((String, List<ImageDraft>) -> Unit)? = null,
    onStop: () -> Unit,
    supportsImages: Boolean = false,
    webSearchSupported: Boolean = false,
    webSearch: Boolean = false,
    onWebSearchChange: ((Boolean) -> Unit)? = null,
    sendBlocked: Boolean = false,
    assist: ComposeAssistDeps? = null,
    initialDraft: String? = null,
    initialImage: String? = null,
    suggestion: Suggestion = Suggestion(""),
    inSession: Boolean = true,
    hintRes: Int? = null,
    isChat: Boolean = false,
) {
    var field by rememberSaveable(stateSaver = TextFieldValue.Saver) {
        val draft = initialDraft.orEmpty()
        mutableStateOf(TextFieldValue(draft, TextRange(draft.length)))
    }
    ApplySuggestion(suggestion) { text -> field = TextFieldValue(text, TextRange(text.length)) }
    val input = field.text
    var images by rememberSaveable {
        mutableStateOf(initialImage?.let(::listOf).orEmpty())
    }
    var selectedWebSearch by rememberSaveable { mutableStateOf(webSearch) }
    LaunchedEffect(webSearch) { selectedWebSearch = webSearch }
    var stagedCamera by rememberSaveable { mutableStateOf<String?>(null) }
    var cameraUnavailable by rememberSaveable { mutableStateOf(false) }
    var plusOpen by rememberSaveable { mutableStateOf(false) }
    var focused by remember { mutableStateOf(false) }
    val picker = rememberImagePicker { picked -> images = (images + picked).take(MAX_IMAGES) }
    val takePhoto =
        rememberCameraCapture(
            onCaptured = { file ->
                stagedCamera = file.path
                images = (images + Uri.fromFile(file).toString()).take(MAX_IMAGES)
            },
            onUnavailable = { cameraUnavailable = true },
        )
    val openVoice =
        rememberVoiceSheet(onInsert = { words ->
            field = textAtEnd(mergeVoiceDraft(field.text, words))
        })
    val windowHeight = LocalWindowInfo.current.containerSize.height
    val maximum = with(LocalDensity.current) { windowHeight.toDp() * TetherRatio.composerMax }
    val onPick: (PlusRow) -> Unit = { row ->
        plusOpen = false
        handlePlusRow(row, field, picker, takePhoto) { field = it }
    }
    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space3)) {
        assist?.let { deps ->
            ComposeAssistPanel(
                deps = deps,
                text = input,
                cursor = field.selection.end,
                onEdit = { edit -> field = edit.toFieldValue() },
            )
        }
        ComposerFrame(focused = focused) {
            StagedImageSlot(images = images, onRemove = { uri ->
                if (stagedCamera != null && uri == Uri.fromFile(File(stagedCamera!!)).toString()) {
                    discardCamera(stagedCamera)
                    stagedCamera = null
                }
                images = images - uri
            })
            ComposerRows(
                plus = { PlusButton(onClick = { plusOpen = true }) },
                field = { rowModifier ->
                    ComposerField(
                        value = field,
                        onValueChange = { field = it },
                        maxHeight = maximum,
                        hint = stringResource(hintRes ?: composerHintRes(inSession)),
                        modifier = rowModifier.onFocusChanged { focused = it.isFocused },
                    )
                },
                bar = { rowModifier ->
                    ComposerBar(
                        running = running,
                        canSend =
                            composerCanSend(
                                input,
                                images.isNotEmpty(),
                                sendBlocked,
                                supportsImages,
                            ),
                        onVoice = openVoice,
                        onStop = onStop,
                        onSend = {
                            val targets =
                                ComposerSendTargets(
                                    onSend = onSend,
                                    onSendImages = onSendImages,
                                    onSent = { sentImages ->
                                        field = TextFieldValue("")
                                        if (sentImages) images = emptyList()
                                    },
                                )
                            sendComposerDraft(input, images, supportsImages, targets)
                        },
                        modifier = rowModifier,
                    )
                },
            )
        }
        ComposerNotices(
            cameraUnavailable = cameraUnavailable,
            imageUnsupported = images.isNotEmpty() && !supportsImages,
        )
    }
    if (plusOpen) {
        PlusSheet(
            draft = input,
            supportsImages = supportsImages,
            webSearchSupported = webSearchSupported,
            webSearch = selectedWebSearch,
            onWebSearchChange = { enabled ->
                selectedWebSearch = enabled
                onWebSearchChange?.invoke(enabled)
            },
            onDismiss = { plusOpen = false },
            onPick = onPick,
            rows = plusRowsFor(inSession, isChat),
        )
    }
}

private fun handlePlusRow(
    row: PlusRow,
    field: TextFieldValue,
    picker: ManagedActivityResultLauncher<String, List<Uri>>,
    takePhoto: () -> Unit,
    onFieldChange: (TextFieldValue) -> Unit,
) {
    when (row) {
        PlusRow.PHOTO -> picker.launch("image/*")
        PlusRow.CAMERA -> takePhoto()
        PlusRow.FILE -> Unit
        PlusRow.MENTION, PlusRow.COMMANDS -> onFieldChange(insertPlusText(row, field))
    }
}

/** Where a composer draft goes: plain text, text with images, and the callback after a send. */
private data class ComposerSendTargets(
    val onSend: (String) -> Unit,
    val onSendImages: ((String, List<ImageDraft>) -> Unit)?,
    val onSent: (Boolean) -> Unit,
)

private fun sendComposerDraft(
    input: String,
    images: List<String>,
    supportsImages: Boolean,
    targets: ComposerSendTargets,
) {
    val text = outgoingText(input)
    if (text != null && images.isEmpty()) {
        targets.onSend(text)
        targets.onSent(false)
    }
    val sendImages = targets.onSendImages
    if (images.isNotEmpty() && sendImages != null && supportsImages) {
        sendImages(text.orEmpty(), images.map { uri -> imageDraft(uri.toUri()) })
        targets.onSent(true)
    }
}

/** The text field with an inline placeholder, not a floating label. It grows up to [maxHeight]. */
@Composable
internal fun ComposerField(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    maxHeight: Dp,
    hint: String,
    modifier: Modifier = Modifier,
) {
    val colors = TetherTheme.colors
    Box(
        modifier =
            modifier
                .fillMaxWidth()
                .padding(start = TetherSpace.space2, end = TetherSpace.space2)
                .padding(top = TetherSpace.space2, bottom = TetherSpace.space1),
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth().heightIn(max = maxHeight),
            textStyle = MaterialTheme.typography.bodyMedium.copy(color = colors.text),
            cursorBrush = SolidColor(colors.accent),
            maxLines = Int.MAX_VALUE,
            decorationBox = { inner ->
                Box {
                    if (value.text.isEmpty()) {
                        Text(
                            text = hint,
                            style = MaterialTheme.typography.bodyMedium,
                            color = colors.text3,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    inner()
                }
            },
        )
    }
}

/** A short line under the composer when the camera cannot be used. */
@Composable
private fun ComposerNotices(
    cameraUnavailable: Boolean,
    imageUnsupported: Boolean,
) {
    val modifier = Modifier.padding(horizontal = TetherSpace.space3)
    if (cameraUnavailable) {
        Text(stringResource(R.string.compose_camera_unavailable), modifier = modifier)
    }
    if (imageUnsupported) {
        Text(stringResource(R.string.composer_image_unsupported), modifier = modifier)
    }
}

/** Shows the staged row only while an image is picked. */
@Composable
private fun StagedImageSlot(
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

private fun DraftEdit.toFieldValue(): TextFieldValue = TextFieldValue(text, TextRange(cursor))

/** The field after a mention or a command goes in. Other rows leave the field as it is. */
private fun insertPlusText(
    row: PlusRow,
    value: TextFieldValue,
): TextFieldValue =
    when (row) {
        PlusRow.MENTION -> {
            val sel = value.selection
            mentionEdit(value.text, sel.min, sel.max).toFieldValue()
        }
        PlusRow.COMMANDS -> commandEdit(value.text)?.toFieldValue() ?: value
        PlusRow.PHOTO, PlusRow.CAMERA, PlusRow.FILE -> value
    }

/** Deletes a camera photo that was staged but is no longer wanted. */
private fun discardCamera(path: String?) {
    path?.let { File(it).delete() }
}

/**
 * True when Send may go out: the field has text or an image, and nothing blocks the send.
 */
internal fun composerCanSend(
    input: String,
    image: String?,
    sendBlocked: Boolean,
    supportsImages: Boolean = true,
): Boolean =
    !sendBlocked && (input.isNotBlank() || image != null) && (image == null || supportsImages)

internal fun composerCanSend(
    input: String,
    hasImages: Boolean,
    sendBlocked: Boolean,
    supportsImages: Boolean,
): Boolean = !sendBlocked && (input.isNotBlank() || hasImages) && (!hasImages || supportsImages)

/** Opens the system picker for images. [onPicked] gets only image URIs. */
@Composable
private fun rememberImagePicker(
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

private fun imageDraft(uri: Uri): ImageDraft = ImageDraft(uri, imageMediaType(uri))

private fun imageMediaType(uri: Uri): String =
    when (uri.path?.substringAfterLast('.', "")?.lowercase()) {
        "jpg", "jpeg" -> "image/jpeg"
        "webp" -> "image/webp"
        "gif" -> "image/gif"
        else -> "image/png"
    }

private const val MAX_IMAGES = 4

/** Blank input never starts a turn. Preserve line breaks inside a message. */
internal fun outgoingText(input: String): String? = input.trim().takeIf(String::isNotEmpty)

/** Adds recognized speech to the draft without erasing text already typed. */
internal fun mergeVoiceDraft(
    draft: String,
    speech: String,
): String = listOf(draft.trimEnd(), speech.trim()).filter(String::isNotEmpty).joinToString(" ")
