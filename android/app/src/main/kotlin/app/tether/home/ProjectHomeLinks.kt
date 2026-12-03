package app.tether.home

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherBorder

/** The rows that open project files, changes, export, and the skill trust switch. */
@Composable
internal fun ProjectLinks(
    onOpenFiles: () -> Unit,
    onOpenChanges: () -> Unit,
    onExport: () -> Unit,
    trust: ProjectSkillTrust?,
    onTrustProjectSkills: (Boolean) -> Unit,
) {
    ListGroup {
        LinkRow(
            R.string.files_home_title,
            R.string.files_home_body,
            TetherIcons.Folder,
            onOpenFiles,
        )
        HorizontalDivider(thickness = TetherBorder.hairline, color = TetherTheme.colors.line)
        LinkRow(
            R.string.git_home_title,
            R.string.git_home_body,
            TetherIcons.GitBranch,
            onOpenChanges,
        )
        HorizontalDivider(thickness = TetherBorder.hairline, color = TetherTheme.colors.line)
        LinkRow(
            R.string.archive_home_export_title,
            R.string.archive_home_export_body,
            TetherIcons.Upload,
            onExport,
        )
        if (trust?.hasProjectSkills == true) {
            val trustLabel = stringResource(R.string.project_trust_switch)
            HorizontalDivider(thickness = TetherBorder.hairline, color = TetherTheme.colors.line)
            ListRow(
                title = trustLabel,
                subtitle =
                    stringResource(
                        if (trust.trusted) {
                            R.string.project_trust_enabled
                        } else {
                            R.string.project_trust_disabled
                        },
                    ),
                trailing = {
                    Switch(
                        checked = trust.trusted,
                        onCheckedChange = onTrustProjectSkills,
                        modifier =
                            Modifier.semantics {
                                contentDescription = trustLabel
                            },
                    )
                },
            )
        }
    }
}

@Composable
private fun LinkRow(
    title: Int,
    subtitle: Int,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    onClick: () -> Unit,
) {
    ListRow(
        title = stringResource(title),
        subtitle = stringResource(subtitle),
        leading = {
            TetherIcon(icon = icon, contentDescription = null, tint = TetherTheme.colors.text2)
        },
        trailing = {
            TetherIcon(
                icon = TetherIcons.ChevronRight,
                contentDescription = null,
                tint = TetherTheme.colors.text3,
            )
        },
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
    )
}
