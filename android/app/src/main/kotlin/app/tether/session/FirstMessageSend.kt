package app.tether.session

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tether.R
import app.tether.messages.AppMessages
import kotlinx.coroutines.CoroutineScope

/**
 * Sends the message typed on Home in a new session: plain text goes as a turn, and text with
 * images goes through the same image turn the composer uses. [hooks] let the screen show the turn
 * as running at once and handle a refused send.
 */
internal fun CoroutineScope.sendFirstMessage(
    context: Context,
    connection: SessionConnection,
    message: FirstMessage,
    messages: AppMessages?,
    hooks: SendHooks,
) {
    if (message.images.isEmpty()) {
        sendTurn(connection, message.text, hooks.onStart, hooks.onFailed)
        return
    }
    sendImageTurn(
        context = context,
        connection = connection,
        text = message.text,
        images = message.images,
        callbacks =
            ImageTurnCallbacks(
                onStart = hooks.onStart,
                onFailed = hooks.onFailed,
                onFailure = { error ->
                    val text =
                        imageSendFailureRes(error)?.let(context::getString)
                            ?: context.getString(R.string.transcript_send_failed)
                    messages?.show(text)
                },
            ),
    )
}

/**
 * Sends the message typed on Home, once, as soon as the new session's empty transcript has loaded.
 * The flag is saved, so a recreation of the screen does not send it again.
 */
@Composable
internal fun StartDraftEffect(
    draft: FirstMessage?,
    connection: SessionConnection?,
    transcriptLoaded: Boolean,
    transcriptEmpty: Boolean,
    send: (SessionConnection, FirstMessage) -> Unit,
) {
    var sent by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(draft, connection, transcriptLoaded, transcriptEmpty) {
        val message = draft ?: return@LaunchedEffect
        val active = connection ?: return@LaunchedEffect
        if (!sent && transcriptLoaded && transcriptEmpty) {
            sent = true
            send(active, message)
        }
    }
}
