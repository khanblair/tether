package app.tether.readiness

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** The live capabilities and missing setup for one project. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReadinessScreen(
    viewModel: ReadinessViewModel,
    projectName: String?,
    onBack: () -> Unit,
    onOpenProjectPicker: () -> Unit,
    canFix: (ReadinessIssue) -> Boolean,
    onFix: (ReadinessIssue) -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val resolvedProjectName =
        projectName ?: (state.content as? ReadinessContent.Loaded)?.report?.projectName
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { viewModel.refresh() }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.readiness_title),
                subtitle = resolvedProjectName,
                navigationIcon = { BackButton(onBack) },
                actions = {
                    TetherIconButton(
                        icon = TetherIcons.Folder,
                        contentDescription = stringResource(R.string.readiness_choose_project),
                        onClick = onOpenProjectPicker,
                    )
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier.padding(padding).fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            resolvedProjectName?.let { ReadinessProjectChip(it, onOpenProjectPicker) }
            PullToRefreshBox(
                isRefreshing = state.refreshing,
                onRefresh = viewModel::refresh,
                modifier = Modifier.weight(1f).fillMaxWidth(),
            ) {
                ReadinessContentView(state, viewModel::refresh, canFix, onFix)
            }
        }
    }
}

@Composable
private fun ReadinessProjectChip(
    projectName: String,
    onOpenProjectPicker: () -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = TetherSpace.space4),
    ) {
        TetherChip(label = projectName, trailingChevron = true, onClick = onOpenProjectPicker)
    }
}

@Composable
private fun ReadinessContentView(
    state: ReadinessUiState,
    onRetry: () -> Unit,
    canFix: (ReadinessIssue) -> Boolean,
    onFix: (ReadinessIssue) -> Unit,
) {
    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(vertical = TetherSpace.space2),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        when (val content = state.content) {
            ReadinessContent.Loading -> ReadinessSkeletonRows()
            ReadinessContent.NoProject ->
                ReadinessMessage(stringResource(R.string.readiness_no_project), null, null)
            is ReadinessContent.Failed ->
                ReadinessMessage(
                    text = stringResource(R.string.readiness_load_failed),
                    action = stringResource(R.string.readiness_try_again),
                    onAction = onRetry,
                )
            is ReadinessContent.Loaded -> ReadinessRows(content.report, canFix, onFix)
        }
    }
}

@Composable
private fun ReadinessMessage(
    text: String,
    action: String?,
    onAction: (() -> Unit)?,
) {
    ListGroup {
        Column(
            modifier = Modifier.padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        ) {
            Text(text = text, color = TetherTheme.colors.text2)
            if (action != null && onAction != null) {
                SecondaryButton(
                    label = action,
                    onClick = onAction,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}
