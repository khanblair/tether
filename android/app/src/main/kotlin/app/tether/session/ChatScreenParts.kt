package app.tether.session

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.home.ProjectSummary
import app.tether.session.compose.CommandScreen

/** The top bar subtitle: "Chat" for a chat, else the project name and its branch. */
@Composable
internal fun transcriptSubtitle(
    isChat: Boolean,
    project: ProjectSummary?,
): String? =
    if (isChat) {
        stringResource(R.string.chat_row_label)
    } else {
        sessionSubtitle(
            projectName = project?.name,
            branch = project?.branch.orEmpty(),
            format = stringResource(R.string.session_subtitle_branch),
        )
    }

/** The Review changes action. A chat has no Git changes to review, so it has none. */
internal fun reviewOpener(
    sheets: SessionSheetEnv?,
    isChat: Boolean,
): (() -> Unit)? = if (isChat) null else screenOpener(sheets, CommandScreen.Diff)
