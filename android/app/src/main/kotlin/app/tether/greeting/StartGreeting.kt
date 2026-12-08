package app.tether.greeting

import androidx.annotation.ArrayRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringArrayResource
import app.tether.R
import app.tether.design.components.GreetingBlock

/** The kind of start screen. Each kind has its own greetings and suggestions. */
enum class GreetingKind(
    @ArrayRes val plain: Int,
    @ArrayRes val named: Int,
    @ArrayRes val suggestions: Int,
) {
    /** A chat with no project: Home, and the empty screen of a new chat. */
    Chat(R.array.greetings_chat, R.array.greetings_chat_named, R.array.suggestions_chat),

    /** A project session: Home with a project chosen, and the empty screen of a new session. */
    Project(
        R.array.greetings_project,
        R.array.greetings_project_named,
        R.array.suggestions_project,
    ),

    /** The Artifacts screen before the first artifact. */
    Artifacts(
        R.array.greetings_artifacts,
        R.array.greetings_artifacts_named,
        R.array.suggestions_artifacts,
    ),
}

/** A suggestion the person tapped, handed to a composer. [version] re-keys the composer. */
data class Suggestion(
    val text: String,
    val version: Int = 0,
) {
    /** The next suggestion, with [text] and a new version. */
    fun next(text: String) = Suggestion(text, version + 1)
}

/** Keeps a [Suggestion] across a rotation or a process restart. */
val SuggestionSaver =
    listSaver<Suggestion, Any>(
        save = { listOf(it.text, it.version) },
        restore = { Suggestion(it[0] as String, it[1] as Int) },
    )

/**
 * The greeting and the suggestion chips for a start screen of [kind]. The line comes from
 * [LocalGreetingSource], so it holds still while the app is open. A tap on a chip calls
 * [onSuggestion] with the chip's text.
 */
@Composable
fun StartGreeting(
    kind: GreetingKind,
    onSuggestion: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val source = LocalGreetingSource.current
    val plain = stringArrayResource(kind.plain).toList()
    val named = stringArrayResource(kind.named).toList()
    val suggestions = stringArrayResource(kind.suggestions).toList()
    val name = remember(source) { source.name() }
    val seed = remember(source) { source.seed() }
    val greeting =
        remember(kind, name, seed) { pickGreeting(plain, named, name, seed + kind.ordinal) }
    GreetingBlock(
        greeting = greeting,
        suggestions = suggestions,
        onSuggestion = onSuggestion,
        modifier = modifier,
    )
}
