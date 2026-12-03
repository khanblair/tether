package app.tether.session.compose

import app.tether.session.compose.CommandEffect.ClearContext
import app.tether.session.compose.CommandEffect.Compact
import app.tether.session.compose.CommandEffect.ExportSession
import app.tether.session.compose.CommandEffect.NewSession
import app.tether.session.compose.CommandEffect.OpenModeSheet
import app.tether.session.compose.CommandEffect.OpenModelSheet
import app.tether.session.compose.CommandEffect.OpenRewindSheet
import app.tether.session.compose.CommandEffect.OpenScreen
import app.tether.session.compose.CommandEffect.Review
import app.tether.session.compose.CommandEffect.RunUserCommand
import app.tether.session.compose.CommandEffect.SendPrompt
import app.tether.session.compose.CommandEffect.SetPlanMode
import app.tether.session.compose.CommandEffect.Unsupported

/** The `kind` strings the core sends for each command kind. */
private const val KIND_ACTION = "action"
private const val KIND_OPEN = "open"
private const val KIND_PROMPT = "prompt"
private const val KIND_SKILL = "skill"
private const val KIND_COMPACT = "compact"
private const val KIND_RUN = "run"
private const val KIND_REVIEW = "review"

/**
 * One row of the command table. [kind] is the core kind the command must have. [effect] builds
 * the effect from the resolved command.
 */
private class CommandRow(
    val kind: String,
    val effect: (CommandResolution.Resolved) -> CommandEffect,
)

private fun action(effect: CommandEffect) = CommandRow(KIND_ACTION) { effect }

private fun open(effect: CommandEffect) = CommandRow(KIND_OPEN) { effect }

private fun openScreen(target: CommandScreen) =
    CommandRow(KIND_OPEN) { resolved -> OpenScreen(target, resolved.arguments) }

private val prompt =
    CommandRow(KIND_PROMPT) { resolved ->
        resolved.prompt?.let { SendPrompt(it) } ?: Unsupported(resolved.name)
    }

/**
 * Every command the app runs itself, keyed by name. The names and kinds mirror the core's built-in
 * registry. Commands that need a model prompt stay in the prompt rows below.
 */
private val commandTable: Map<String, CommandRow> =
    mapOf(
        "new" to action(NewSession),
        "clear" to action(ClearContext),
        "compact" to CommandRow(KIND_COMPACT) { resolved -> Compact(resolved.arguments) },
        "plan" to action(SetPlanMode),
        "export" to action(ExportSession),
        "model" to open(OpenModelSheet),
        "mode" to open(OpenModeSheet),
        "rewind" to open(OpenRewindSheet),
        "diff" to openScreen(CommandScreen.Diff),
        "linux" to openScreen(CommandScreen.Linux),
        "ci" to openScreen(CommandScreen.CiRuns),
        "cost" to openScreen(CommandScreen.Cost),
        "context" to openScreen(CommandScreen.Context),
        "skills" to openScreen(CommandScreen.Skills),
        "memory" to openScreen(CommandScreen.Memory),
        "vault" to openScreen(CommandScreen.Vault),
        "doctor" to openScreen(CommandScreen.Doctor),
        "help" to openScreen(CommandScreen.Help),
        "run" to CommandRow(KIND_RUN) { resolved -> RunUserCommand(resolved.arguments) },
        "commit" to prompt,
        "push" to prompt,
        "pr" to prompt,
        "review" to CommandRow(KIND_REVIEW) { Review },
        "init" to prompt,
    )

/**
 * Maps a resolved core command to the effect the app runs. A name the table does not know, or a
 * core kind that does not match the table, gives [Unsupported]; an unknown name is never sent as
 * a prompt. The `skill` kind is the one exception (see [skillEffect]). A prompt command without
 * its prompt text also gives [Unsupported].
 */
fun commandEffectOf(resolved: CommandResolution.Resolved): CommandEffect {
    if (resolved.kind == KIND_SKILL) return skillEffect(resolved)
    val row = commandTable[resolved.name]
    return if (row != null && row.kind == resolved.kind) {
        row.effect(resolved)
    } else {
        Unsupported(resolved.name)
    }
}

/**
 * A skill command, such as `/tdd fix the bug`. Only the core's installed skills have this kind, so
 * the name is not checked against the table; a project command file never gets here. The prompt
 * text tells the agent to load the skill. Without it the command is [Unsupported].
 */
private fun skillEffect(resolved: CommandResolution.Resolved): CommandEffect =
    resolved.prompt?.let { SendPrompt(it) } ?: Unsupported(resolved.name)
