package app.tether.connectorplatform

/** Everything the connector service needs from the core runtime, in one object. */
internal interface ConnectorBackend :
    ConnectorPort,
    ConnectorOutbox,
    ConnectorAnnouncer {
    /** How many approval messages are waiting for an answer. */
    fun pendingApprovalCount(): Int
}
