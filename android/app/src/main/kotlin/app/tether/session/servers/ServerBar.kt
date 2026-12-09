package app.tether.session.servers

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The compact process bar above the composer and its optional preview-ready line. The bar is
 * chrome that takes room from the transcript, so it stays small: one 48 dp row per line. A running
 * server already has a Preview button, so the preview-ready line shows only for a file preview.
 * [preview] clears when it is opened or the next turn starts. The close button hides the bar
 * until a new server or a new file preview shows up; it never stops a server.
 */
@Composable
fun ServerBar(
    state: ServerState,
    preview: ServerPreviewTarget?,
    onPreview: (ServerPreviewTarget) -> Unit,
    onStop: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var hiddenIds by remember { mutableStateOf(emptySet<String>()) }
    var hiddenFile by remember { mutableStateOf<ServerPreviewTarget.File?>(null) }
    val requested = preview as? ServerPreviewTarget.File
    // A later request for the same file is a new request, so it shows again.
    LaunchedEffect(requested) { if (requested == null) hiddenFile = null }
    val running = state.running.filter { it.id !in hiddenIds }
    val file = requested.takeUnless { it == hiddenFile }
    if (running.isEmpty() && file == null) return
    var expanded by remember(running.size) { mutableStateOf(false) }
    val dismiss = {
        hiddenIds = hiddenIds + running.map { it.id }
        hiddenFile = file ?: hiddenFile
    }
    val shape = RoundedCornerShape(TetherRadius.md)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .border(TetherBorder.hairline, TetherTheme.colors.line, shape)
                .padding(horizontal = TetherSpace.space3, vertical = TetherSpace.space1),
    ) {
        if (running.isNotEmpty()) {
            RunningServers(
                running = running,
                expanded = expanded,
                onToggleExpanded = { expanded = !expanded },
                onPreview = onPreview,
                onStop = onStop,
                onDismiss = dismiss,
            )
            if (expanded && running.size > 1) {
                running.forEach { process -> ProcessRow(process) }
            }
        }
        file?.let { target ->
            PreviewReady(
                onOpen = { onPreview(target) },
                onDismiss = dismiss.takeIf { running.isEmpty() },
            )
        }
    }
}

/** The narrowest bar width, in dp, that holds the title, both actions and close on one line. */
private val SAME_LINE_MIN_WIDTH = 320.dp

@Composable
private fun RunningServers(
    running: List<ServerProcess>,
    expanded: Boolean,
    onToggleExpanded: () -> Unit,
    onPreview: (ServerPreviewTarget) -> Unit,
    onStop: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val first = running.first()
    val preview = running.firstNotNullOfOrNull { it.previewTarget() }
    val title =
        when (val label = ServerState(running).barLabel()) {
            is ServerBarLabel.Port -> stringResource(R.string.server_on_port, label.port.toInt())
            is ServerBarLabel.Count ->
                pluralStringResource(R.plurals.server_running_count, label.count, label.count)
        }
    val chevron: @Composable () -> Unit = {
        if (running.size > 1) ExpandButton(expanded = expanded, onClick = onToggleExpanded)
    }
    val close: @Composable () -> Unit = { DismissButton(onDismiss) }
    val actions: @Composable () -> Unit = {
        ServerActions(
            canPreview = preview != null,
            onPreview = { preview?.let(onPreview) },
            onStop = { onStop(first.id) },
        )
    }
    BoxWithConstraints {
        if (maxWidth >= SAME_LINE_MIN_WIDTH) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                ServerTitle(title = title, modifier = Modifier.weight(1f))
                chevron()
                actions()
                close()
            }
        } else {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ServerTitle(title = title, modifier = Modifier.weight(1f))
                    chevron()
                    close()
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) { actions() }
            }
        }
    }
}

/** The globe and the one-line title. The title ends in an ellipsis when the actions need room. */
@Composable
private fun ServerTitle(
    title: String,
    modifier: Modifier = Modifier,
) {
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        TetherIcon(
            icon = TetherIcons.Globe,
            contentDescription = null,
            tint = TetherTheme.colors.text2,
            size = TetherSize.iconS,
        )
        Spacer(Modifier.width(TetherSpace.space2))
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            color = TetherTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun DismissButton(onClick: () -> Unit) {
    TetherIconButton(
        icon = TetherIcons.X,
        contentDescription = stringResource(R.string.server_dismiss),
        onClick = onClick,
    )
}

@Composable
private fun ExpandButton(
    expanded: Boolean,
    onClick: () -> Unit,
) {
    TetherIconButton(
        icon = if (expanded) TetherIcons.ChevronUp else TetherIcons.ChevronDown,
        contentDescription =
            stringResource(if (expanded) R.string.server_collapse else R.string.server_expand),
        onClick = onClick,
    )
}

@Composable
private fun ServerActions(
    canPreview: Boolean,
    onPreview: () -> Unit,
    onStop: () -> Unit,
) {
    TetherTextButton(
        label = stringResource(R.string.server_preview),
        onClick = onPreview,
        enabled = canPreview,
    )
    TetherTextButton(
        label = stringResource(R.string.server_stop),
        onClick = onStop,
        tone = TextButtonTone.Danger,
    )
}

@Composable
private fun ProcessRow(process: ServerProcess) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = TetherSpace.space6),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = process.command.ifBlank { process.id },
            style = TetherTheme.monoSmall,
            color = TetherTheme.colors.text2,
            modifier = Modifier.weight(1f),
        )
        process.port?.let { port ->
            Text(
                text = stringResource(R.string.server_port, port.toInt()),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text3,
            )
        }
    }
}

@Composable
private fun PreviewReady(
    onOpen: () -> Unit,
    onDismiss: (() -> Unit)?,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.server_preview_ready),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
            modifier = Modifier.weight(1f),
        )
        TetherTextButton(label = stringResource(R.string.server_open), onClick = onOpen)
        onDismiss?.let { DismissButton(it) }
    }
}

private fun ServerProcess.previewTarget(): ServerPreviewTarget? =
    port?.let { port -> ServerPreviewTarget.Server("http://127.0.0.1:$port", id) }
