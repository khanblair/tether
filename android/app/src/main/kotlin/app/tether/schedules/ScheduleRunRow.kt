package app.tether.schedules

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace

@Composable
internal fun ScheduleRunRow(
    run: ScheduleRun,
    onOpenSession: (String) -> Unit,
) {
    ListGroup {
        ListRow(
            title = stringResource(run.status.labelRes()),
            subtitle = dateText(run.startedAtMillis ?: run.scheduledAtMillis),
            onClick = run.sessionId?.let { id -> { onOpenSession(id) } },
        )
        run.reason?.takeIf(String::isNotBlank)?.let { reason ->
            Text(
                text = reason,
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
                modifier =
                    Modifier.padding(
                        horizontal = TetherSpace.space4,
                        vertical = TetherSpace.space2,
                    ),
            )
        }
        run.sessionId?.let { id ->
            TetherTextButton(
                label = stringResource(R.string.schedules_open_session),
                onClick = { onOpenSession(id) },
                modifier = Modifier.padding(horizontal = TetherSpace.space4),
            )
        }
        if (run.status == ScheduleRunStatus.WaitingApproval) {
            Text(
                text = stringResource(R.string.schedules_approval_hint),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
                modifier =
                    Modifier.padding(
                        horizontal = TetherSpace.space4,
                        vertical = TetherSpace.space2,
                    ),
            )
        }
    }
}
