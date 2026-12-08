package app.tether.design.components

import androidx.compose.runtime.Immutable

/**
 * One button of a [TetherDialog]: its [label], whether it can be tapped, and what a tap does.
 * [onClick] is last, so a call can pass it as a trailing lambda.
 */
@Immutable
class DialogAction(
    val label: String,
    val enabled: Boolean = true,
    val onClick: () -> Unit,
)
