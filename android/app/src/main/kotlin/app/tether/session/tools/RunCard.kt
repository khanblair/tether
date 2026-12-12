package app.tether.session.tools

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus

/**
 * A `run` call: the command in the mono style, the executor badge, and the status. While it
 * runs, the last [RUN_TAIL_LINES] lines show; once it has finished, the output collapses after
 * [OUTPUT_COLLAPSE_LINES] lines. A finished run also shows its exit code and elapsed time. A
 * failed or timed-out sandbox run offers "Run elsewhere" through [onRunElsewhere], with the
 * call id.
 */
@Composable
fun RunCard(
    call: ToolCallUi,
    expanded: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
    animateRunning: Boolean = false,
    onRunElsewhere: (String) -> Unit = {},
    fullOutput: FullOutputState = FullOutputState.Idle,
    onLoadFullOutput: ((String) -> Unit)? = null,
    compact: Boolean = false,
) {
    val target = parseRunTarget(call.target)
    val summary = collapsesToSummary(call, compact)
    val showCommand = summary && !isPlainCommand(target.command) && !call.isServerStart()
    ToolCardSurface(modifier = modifier) {
        RunHeader(
            call = call,
            target = target,
            expanded = expanded,
            onToggle = onToggle,
            animateRunning = animateRunning,
            summary = summary,
        )
        if (!summary || expanded) {
            if (showCommand) RunCommandText(target.command)
            RunOutput(
                call = call,
                expanded = expanded,
                onToggle = onToggle,
                fullOutput = fullOutput,
                onLoadFullOutput = onLoadFullOutput,
            )
            RunFooterLine(call = call)
        }
        if (canRunElsewhere(call.status, target.executor)) {
            SecondaryButton(
                label = stringResource(R.string.tools_run_elsewhere),
                onClick = { onRunElsewhere(call.id) },
                modifier = Modifier.toolBodyPadding(),
            )
        }
    }
}

/**
 * The lines a run card shows. While the run is going this is the live tail; once it has finished
 * it is the output collapsed to [OUTPUT_COLLAPSE_LINES] lines, or all of it when [expanded].
 */
private fun runLines(
    call: ToolCallUi,
    expanded: Boolean,
    output: String = call.output,
): CollapsedOutput {
    if (call.status != ToolStatus.Running) return collapseOutput(output, expanded)
    val tail = tailLines(output, keep = if (expanded) Int.MAX_VALUE else RUN_TAIL_LINES)
    return CollapsedOutput(
        text = tail.lines.joinToString("\n"),
        totalLines = tail.lines.size + tail.hidden,
        hiddenLines = tail.hidden,
    )
}

/**
 * The command, with its executor badge and status. Tapping it expands or collapses the output.
 * With [summary], a command that is not plain shows as "Ran a command", and the card always
 * expands to the command and its output.
 */
@Composable
private fun RunHeader(
    call: ToolCallUi,
    target: RunTarget,
    expanded: Boolean,
    onToggle: () -> Unit,
    animateRunning: Boolean,
    summary: Boolean,
) {
    ToolHeader(
        icon = TetherIcons.Terminal,
        expandable = summary || runLines(call, expanded = false).hiddenLines > 0,
        expanded = expanded,
        onToggle = onToggle,
    ) {
        if (call.isServerStart()) {
            ToolTitleText(title = toolTitle(call))
        } else if (summary && !isPlainCommand(target.command)) {
            Text(
                text = stringResource(R.string.tools_run_command_summary),
                style = MaterialTheme.typography.labelLarge,
                color = TetherTheme.colors.text,
            )
        } else {
            Text(
                text = target.command,
                style = TetherTheme.monoLabel,
                color = TetherTheme.colors.text,
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            ExecutorBadge(executor = target.executor)
            if (target.executor != null) {
                Spacer(Modifier.width(TetherSpace.space2))
            }
            ToolStatusLine(status = call.status, animateRunning = animateRunning)
        }
    }
}

/** True for a run that starts a background server. Its title shows the command. */
private fun ToolCallUi.isServerStart(): Boolean = toolTitle(this).kind == ToolTitleKind.RunServer

/** The full command, shown above the output when a collapsed run card is opened. */
@Composable
private fun RunCommandText(command: String) {
    Text(
        text = command,
        style = TetherTheme.monoLabel,
        color = TetherTheme.colors.text2,
        modifier = Modifier.toolBodyPadding(),
    )
}

/** The output: the live tail while the run goes, or the collapsed output once it has finished. */
@Composable
private fun RunOutput(
    call: ToolCallUi,
    expanded: Boolean,
    onToggle: () -> Unit,
    fullOutput: FullOutputState,
    onLoadFullOutput: ((String) -> Unit)?,
) {
    val colors = TetherTheme.colors
    if (stripRunHeader(call.output).isEmpty()) {
        if (call.status == ToolStatus.Running) {
            Text(
                text = stringResource(R.string.tools_output_none),
                style = MaterialTheme.typography.bodySmall,
                color = colors.text3,
                modifier = Modifier.toolBodyPadding(),
            )
        }
        return
    }
    FullOutputSection(
        output = call.output,
        fullOutput = fullOutput,
        onLoadFullOutput = onLoadFullOutput,
        modifier = Modifier,
    ) { displayText ->
        val body = stripRunHeader(displayText)
        val shown = runLines(call, expanded, output = body)
        val collapsed = runLines(call, expanded = false, output = body)
        Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
            if (call.outputTruncated) {
                Text(
                    text = stringResource(R.string.tools_output_truncated),
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.text3,
                )
            }
            OutputText(text = shown.text)
            if (collapsed.hiddenLines > 0) {
                RunToggle(
                    running = call.status == ToolStatus.Running,
                    expanded = expanded,
                    lineCount = collapsed.totalLines,
                    hidden = collapsed.hiddenLines,
                    onToggle = onToggle,
                )
            }
        }
    }
}

/** The control under the output: the tail toggle while running, the collapse toggle after. */
@Composable
private fun RunToggle(
    running: Boolean,
    expanded: Boolean,
    lineCount: Int,
    hidden: Int,
    onToggle: () -> Unit,
) {
    if (running) {
        RunLinesToggle(expanded = expanded, hidden = hidden, onToggle = onToggle)
    } else {
        OutputCollapseToggle(lineCount = lineCount, expanded = expanded, onToggle = onToggle)
    }
}

/** "Show all" with the hidden count while collapsed, or "Show less" while expanded. */
@Composable
private fun RunLinesToggle(
    expanded: Boolean,
    hidden: Int,
    onToggle: () -> Unit,
) {
    if (expanded) {
        TetherTextButton(label = stringResource(R.string.tools_show_less), onClick = onToggle)
    } else {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = pluralStringResource(R.plurals.tools_lines_hidden, hidden, hidden),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text3,
            )
            Spacer(Modifier.width(TetherSpace.space2))
            TetherTextButton(label = stringResource(R.string.tools_show_all), onClick = onToggle)
        }
    }
}

/** The exit code and elapsed time of a finished run. Nothing shows while it runs. */
@Composable
private fun RunFooterLine(call: ToolCallUi) {
    if (call.status == ToolStatus.Running) return
    val footer = call.runFooter() ?: return
    Row(
        modifier = Modifier.toolBodyPadding(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        footer.exitCode?.let { code -> ExitCodeLabel(code = code) }
        if (footer.exitCode != null && footer.durationMs != null) {
            Spacer(Modifier.width(TetherSpace.space2))
        }
        footer.durationMs?.let { durationMs -> ElapsedLabel(durationMs = durationMs) }
    }
}

/** The exit code. A non-zero code has an icon and the error tone, so color is not the only sign. */
@Composable
private fun ExitCodeLabel(code: Int) {
    val colors = TetherTheme.colors
    val failed = code != 0
    val tint = if (failed) colors.danger else colors.text2
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (failed) {
            TetherIcon(
                icon = TetherIcons.CircleX,
                contentDescription = null,
                tint = tint,
                size = TetherSize.iconS,
            )
            Spacer(Modifier.width(TetherSpace.space1))
        }
        Text(
            text = stringResource(R.string.tools_run_exit_code, code),
            style = MaterialTheme.typography.labelSmall,
            color = tint,
        )
    }
}

/** The elapsed time: "1.2 s" under a minute, "2 min 4 s" from a minute on. */
@Composable
private fun ElapsedLabel(durationMs: Long) {
    val elapsed = elapsedOf(durationMs)
    val text =
        if (elapsed.minutes == 0L) {
            stringResource(R.string.tools_run_elapsed_seconds, elapsed.seconds, elapsed.tenths)
        } else {
            stringResource(R.string.tools_run_elapsed_minutes, elapsed.minutes, elapsed.seconds)
        }
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = TetherTheme.colors.text3,
    )
}
