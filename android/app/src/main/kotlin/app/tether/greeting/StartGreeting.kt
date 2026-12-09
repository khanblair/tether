package app.tether.greeting

import androidx.annotation.ArrayRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.unit.Dp
import app.tether.R
import app.tether.design.components.GreetingBlock
import app.tether.design.tokens.TetherSpace

/**
 * The kind of empty screen. Each kind has its own greetings. The start kinds (Chat, Project,
 * Artifacts) also have suggestions, because they have a composer to put them in. The list kinds
 * have none.
 */
enum class GreetingKind(
    @ArrayRes val plain: Int,
    @ArrayRes val named: Int,
    @ArrayRes val suggestions: Int? = null,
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

    /** The Sessions screen with no session. */
    ListSessions(R.array.greetings_list_sessions, R.array.greetings_list_sessions_named),

    /** The Projects screen with no project. */
    ListProjects(R.array.greetings_list_projects, R.array.greetings_list_projects_named),

    /** The Scheduled tasks screen with no task. */
    ListTasks(R.array.greetings_list_tasks, R.array.greetings_list_tasks_named),

    /** The Skills and Memory screens with nothing saved. */
    ListKnowledge(R.array.greetings_list_knowledge, R.array.greetings_list_knowledge_named),

    /** The MCP servers screen with no server. */
    ListTools(R.array.greetings_list_tools, R.array.greetings_list_tools_named),

    /** The Runs screen with nothing run. */
    ListRuns(R.array.greetings_list_runs, R.array.greetings_list_runs_named),

    /** The Usage and cost screen before any usage. */
    ListUsage(R.array.greetings_list_usage, R.array.greetings_list_usage_named),
}

/** A suggestion the person tapped, handed to a composer. A new [version] puts [text] in it. */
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
 * [onSuggestion] with the chip's text. A screen that pads its own content passes a zero
 * [sidePadding].
 */
@Composable
fun StartGreeting(
    kind: GreetingKind,
    onSuggestion: (String) -> Unit,
    modifier: Modifier = Modifier,
    sidePadding: Dp = TetherSpace.space4,
) {
    val suggestions = kind.suggestions?.let { stringArrayResource(it).toList() }.orEmpty()
    GreetingBlock(
        greeting = rememberGreeting(kind),
        modifier = modifier,
        suggestions = suggestions,
        onSuggestion = onSuggestion,
        sidePadding = sidePadding,
    )
}

/**
 * The greeting for an empty list of [kind], with the screen's own [body] under it when that says
 * what to do. A list has no composer, so there are no chips. The greeting replaces the old plain
 * "nothing here yet" line.
 */
@Composable
fun ListGreeting(
    kind: GreetingKind,
    modifier: Modifier = Modifier,
    body: String? = null,
) {
    GreetingBlock(greeting = rememberGreeting(kind), modifier = modifier, body = body)
}

@Composable
private fun rememberGreeting(kind: GreetingKind): String {
    val source = LocalGreetingSource.current
    val plain = stringArrayResource(kind.plain).toList()
    val named = stringArrayResource(kind.named).toList()
    val name = remember(source) { source.name() }
    val seed = remember(source) { source.seed() }
    return remember(kind, name, seed) { pickGreeting(plain, named, name, seed + kind.ordinal) }
}
