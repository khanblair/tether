package app.tether.session.context

import app.tether.session.compose.ComposerCommand

/** The groups the Help screen lists commands under, in display order. */
enum class HelpGroup {
    Session,
    Project,
    Tools,
    Skills,
}

/** One group and its commands, in the order the core lists them. */
data class HelpCommandGroup(
    val group: HelpGroup,
    val commands: List<ComposerCommand>,
)

/** The group of each built-in command, by name. A name not in this map is an installed skill. */
private val builtinGroups: Map<String, HelpGroup> =
    mapOf(
        "new" to HelpGroup.Session,
        "clear" to HelpGroup.Session,
        "compact" to HelpGroup.Session,
        "model" to HelpGroup.Session,
        "mode" to HelpGroup.Session,
        "plan" to HelpGroup.Session,
        "rewind" to HelpGroup.Session,
        "export" to HelpGroup.Session,
        "diff" to HelpGroup.Project,
        "commit" to HelpGroup.Project,
        "push" to HelpGroup.Project,
        "pr" to HelpGroup.Project,
        "init" to HelpGroup.Project,
        "review" to HelpGroup.Project,
        "ci" to HelpGroup.Project,
        "run" to HelpGroup.Tools,
        "linux" to HelpGroup.Tools,
        "cost" to HelpGroup.Tools,
        "context" to HelpGroup.Tools,
        "doctor" to HelpGroup.Tools,
        "memory" to HelpGroup.Tools,
        "vault" to HelpGroup.Tools,
        "help" to HelpGroup.Tools,
        "skills" to HelpGroup.Skills,
    )

/**
 * Sorts [commands] into groups. A built-in name goes to its group. Any other name is an installed
 * skill and goes to Skills. Groups with no commands are left out.
 */
fun groupHelpCommands(commands: List<ComposerCommand>): List<HelpCommandGroup> {
    val byGroup = commands.groupBy { builtinGroups[it.name] ?: HelpGroup.Skills }
    return HelpGroup.entries.mapNotNull { group ->
        byGroup[group]?.let { HelpCommandGroup(group = group, commands = it) }
    }
}
