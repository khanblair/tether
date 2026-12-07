package app.tether.design.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetState
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first

/**
 * A modal bottom sheet with a [title] and [content]. A sheet whose content is taller than half the
 * screen opens at half height, and a drag up takes it to the full screen. A shorter sheet wraps its
 * content. When the keyboard opens, the sheet goes to full height, so a field in it is not hidden
 * behind the keyboard. The content rises above the keyboard and keeps clear of the navigation bar.
 * The bar's space is counted once: the keyboard covers it while the keyboard is up.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TetherSheet(
    title: String,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = false)
    val keyboardUp = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    SettleAtHalf(sheetState, rememberUpdatedState(keyboardUp))
    LaunchedEffect(keyboardUp) { if (keyboardUp) sheetState.expand() }
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        modifier = modifier,
        containerColor = TetherTheme.colors.surface,
        shape = RoundedCornerShape(topStart = TetherRadius.lg, topEnd = TetherRadius.lg),
    ) {
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .imePadding()
                    .windowInsetsPadding(WindowInsets.navigationBars.exclude(WindowInsets.ime))
                    .padding(bottom = TetherSpace.space4),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                color = TetherTheme.colors.text,
                modifier =
                    Modifier
                        .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space4)
                        .semantics { heading() },
            )
            content()
        }
    }
}

/**
 * Material opens a sheet at the state its first size allows. A sheet that is short then, such as a
 * list that still loads, opens expanded, and stays expanded when the list arrives, so it fills the
 * screen. This settles such a sheet at half height, once, the first time it is tall enough to have
 * that state. A sheet that opens at half height, or one the keyboard reached first, is left alone.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettleAtHalf(
    state: SheetState,
    keyboardUp: State<Boolean>,
) {
    LaunchedEffect(state) {
        val settle =
            snapshotFlow {
                val value = state.currentValue
                when {
                    keyboardUp.value || value == SheetValue.PartiallyExpanded -> false
                    value == SheetValue.Expanded && state.hasPartiallyExpandedState -> true
                    else -> null
                }
            }.filterNotNull().first()
        if (settle) state.partialExpand()
    }
}
