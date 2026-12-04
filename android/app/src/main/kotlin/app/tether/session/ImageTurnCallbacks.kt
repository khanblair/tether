package app.tether.session

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.core.generated.SessionRuntimeException
import app.tether.files.FilesGateway
import app.tether.messages.AppMessages
import app.tether.session.compose.CommandHooks
import app.tether.session.compose.ComposeAssistDeps
import app.tether.session.compose.rememberCommandSend
import app.tether.session.compose.skippedMentionsLine
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException

/** What a send reports: [onStart] runs first, [onFailed] runs when the core refuses the send. */
internal class SendHooks(
    val onStart: () -> Unit,
    val onFailed: () -> Unit,
)

internal data class ImageTurnCallbacks(
    val onStart: () -> Unit,
    val onFailed: () -> Unit,
    val onFailure: (Throwable) -> Unit,
)

/** Reads staged image bytes off the main thread, then sends them with the same turn. */
internal fun CoroutineScope.sendImageTurn(
    context: Context,
    connection: SessionConnection,
    text: String,
    images: List<ImageDraft>,
    callbacks: ImageTurnCallbacks,
) {
    callbacks.onStart()
    launch {
        try {
            val inputs = withContext(Dispatchers.IO) { context.readImageInputs(images) }
            withContext(Dispatchers.IO) { connection.send(text, inputs) }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: IOException) {
            callbacks.reportFailure(error)
        } catch (error: SecurityException) {
            callbacks.reportFailure(error)
        } catch (error: SessionRuntimeException) {
            callbacks.reportFailure(error)
        }
    }
}

private fun ImageTurnCallbacks.reportFailure(error: Throwable) {
    onFailed()
    onFailure(error)
}

@Composable
internal fun ComposerControls(
    connection: SessionConnection,
    modelId: String,
    running: Boolean,
    onSendStart: () -> Unit,
    onSendFailed: () -> Unit,
    sendBlocked: Boolean = false,
    files: FilesGateway? = null,
    messages: AppMessages? = null,
    commands: CommandHooks? = null,
    mode: SessionMode = SessionMode.ACCEPT_EDITS,
    supportsImages: Boolean = false,
    webSearchSupported: Boolean = false,
    webSearch: Boolean = false,
    onOpenMode: (() -> Unit)? = null,
    onOpenModel: (() -> Unit)? = null,
    initialDraft: String? = null,
    initialImage: String? = null,
) {
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    val skippedText = stringResource(R.string.compose_skipped_files)
    val assist =
        remember(connection, files) {
            files?.let { ComposeAssistDeps(connection.commands, it, connection.projectId) }
        }
    val sendPlain: (String) -> Unit = { text ->
        scope.sendTurn(connection, text, onSendStart, onSendFailed) { skipped ->
            messages?.show(skippedText.format(skippedMentionsLine(skipped)))
        }
    }
    val sendImages: (String, List<ImageDraft>) -> Unit = { text, images ->
        scope.sendImageTurn(
            context = context,
            connection = connection,
            text = text,
            images = images,
            callbacks =
                ImageTurnCallbacks(
                    onStart = onSendStart,
                    onFailed = onSendFailed,
                    onFailure = { error ->
                        val message =
                            imageSendFailureRes(error)?.let(context::getString)
                                ?: context.getString(R.string.transcript_send_failed)
                        messages?.show(message)
                    },
                ),
        )
    }
    Composer(
        modelLabel = modelId,
        mode = mode,
        running = running,
        onSend = rememberCommandSend(connection, commands, messages, sendPlain),
        onStop = { scope.launch(Dispatchers.IO) { connection.stop() } },
        onOpenModel = onOpenModel,
        onOpenMode = onOpenMode,
        supportsImages = supportsImages,
        onSendImages = sendImages,
        webSearchSupported = webSearchSupported,
        webSearch = webSearch,
        onWebSearchChange = { enabled ->
            scope.launch(Dispatchers.IO) {
                runCatching { connection.settings.setWebSearch(connection.sessionId, enabled) }
                    .onFailure {
                        messages?.show(context.getString(R.string.composer_web_search_failure))
                    }
            }
        },
        sendBlocked = sendBlocked,
        assist = assist,
        initialDraft = initialDraft,
        initialImage = initialImage,
    )
}
