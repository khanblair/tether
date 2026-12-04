package app.tether.session

import androidx.compose.runtime.saveable.Saver
import androidx.core.net.toUri
import java.util.concurrent.ConcurrentHashMap

/** The first message of a new session, typed on Home: its text and the images added with plus. */
data class FirstMessage(
    val text: String,
    val images: List<ImageDraft> = emptyList(),
) {
    /** True when there is nothing to send. */
    val isEmpty: Boolean get() = text.isBlank() && images.isEmpty()
}

/**
 * The message typed on Home, kept until the new session's screen takes it. Home creates the
 * session, then opens it; the session screen takes the message once and sends it. Taking removes
 * it, so a message goes out one time only. The message stays in memory and never in a route, so a
 * long message cannot overflow a navigation argument.
 */
class StartDrafts {
    private val drafts = ConcurrentHashMap<String, FirstMessage>()

    /** Keeps [message] for the session with [sessionId]. An empty message is not kept. */
    fun put(
        sessionId: String,
        message: FirstMessage,
    ) {
        if (!message.isEmpty) drafts[sessionId] = message
    }

    /** Keeps [text] for the session with [sessionId]. A blank text is not kept. */
    fun put(
        sessionId: String,
        text: String,
    ) = put(sessionId, FirstMessage(text))

    /** Returns the message kept for [sessionId] and forgets it, or null when there is none. */
    fun take(sessionId: String): FirstMessage? = drafts.remove(sessionId)
}

/** Saves a taken message across a recreation of the screen, so it still goes out once. */
val FirstMessageSaver: Saver<FirstMessage?, Any> =
    Saver(
        save = { message ->
            message?.let {
                listOf(it.text) +
                    it.images.flatMap { image -> listOf(image.uri.toString(), image.mediaType) }
            }
                ?: emptyList<String>()
        },
        restore = { saved ->
            @Suppress("UNCHECKED_CAST")
            val parts = saved as List<String>
            if (parts.isEmpty()) {
                null
            } else {
                FirstMessage(
                    text = parts.first(),
                    images =
                        parts.drop(1).chunked(2).map { (uri, type) ->
                            ImageDraft(uri.toUri(), type)
                        },
                )
            }
        },
    )
