package app.tether.session.context

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.session.compose.ComposerCommand
import app.tether.settings.SettingsPage

/**
 * The Help screen: every built-in command with a one-line description, then the installed skills,
 * in groups. [state] holds the loading and failure states. A command that is off shows what it
 * needs.
 */
@Composable
fun HelpScreen(
    state: HelpUiState,
    onRetry: () -> Unit,
    onBack: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.context_help_help_title), onBack = onBack) {
        when {
            state.failed -> RetryBlock(stringResource(R.string.context_help_help_failed), onRetry)
            state.loading -> LoadingLine(stringResource(R.string.context_help_loading_help))
            else -> state.groups.forEach { HelpGroupSection(section = it) }
        }
    }
}

/** A group heading, then its commands in one bordered list. */
@Composable
private fun HelpGroupSection(section: HelpCommandGroup) {
    SectionTitle(text = groupTitle(section.group))
    ListGroup {
        section.commands.forEach { HelpCommandRow(command = it) }
    }
}

/** The command with its argument hint, and its description. An off command says what it needs. */
@Composable
private fun HelpCommandRow(command: ComposerCommand) {
    val usage = command.argsHint?.let { " $it" }.orEmpty()
    val unavailable =
        command.requires?.let { stringResource(R.string.context_help_unavailable, it) }
    ListRow(
        title = "/${command.name}$usage",
        subtitle = listOfNotNull(command.description, unavailable).joinToString(" "),
        enabled = command.available,
    )
}

@Composable
private fun groupTitle(group: HelpGroup): String =
    when (group) {
        HelpGroup.Session -> stringResource(R.string.context_help_group_session)
        HelpGroup.Project -> stringResource(R.string.context_help_group_project)
        HelpGroup.Tools -> stringResource(R.string.context_help_group_tools)
        HelpGroup.Skills -> stringResource(R.string.context_help_group_skills)
    }
