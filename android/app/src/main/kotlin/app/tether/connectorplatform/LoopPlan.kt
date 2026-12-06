package app.tether.connectorplatform

import app.tether.settings.connectors.ChatConnectorKind

/** Which connector loops to stop and which to start, so the running ones match the wanted ones. */
internal data class LoopPlan(
    val stop: Set<ChatConnectorKind>,
    val start: Set<ChatConnectorKind>,
)

internal fun planLoops(
    wanted: Set<ChatConnectorKind>,
    running: Set<ChatConnectorKind>,
): LoopPlan = LoopPlan(stop = running - wanted, start = wanted - running)
