package app.tether.settings.mcp

/**
 * One placeholder or literal slot of an imported server. [name] is the variable the person types
 * (for example API_KEY). [prefix] is the text kept before the value, such as "Bearer ". The
 * slot holds no value, so it has no secret to hide.
 */
data class McpImportSlot(
    val name: String,
    val prefix: String,
    val needsValue: Boolean,
)

/**
 * One server found in a pasted config. [address] is the URL template or the display command with
 * secret values masked. A non-null [problem] means the server is listed but will be skipped.
 */
data class McpImportServer(
    val name: String,
    val transport: String,
    val address: String,
    val headers: List<McpImportSlot>,
    val env: List<McpImportSlot>,
    val urlSecrets: List<McpImportSlot>,
    val notes: List<String>,
    val problem: String?,
) {
    /** True when the server can be imported. */
    val valid: Boolean get() = problem == null

    /** True for a local program, which the person must confirm before it runs. */
    val isStdio: Boolean get() = transport == TRANSPORT_STDIO

    companion object {
        /** The transport word the core uses for a local program. */
        const val TRANSPORT_STDIO = "stdio"
    }
}

/** The result of a parsed config. [variables] lists each name the person must type, once. */
data class McpImportPreview(
    val servers: List<McpImportServer>,
    val variables: List<String>,
) {
    /** The number of servers that can be imported. */
    val validCount: Int get() = servers.count { it.valid }
}

/** What the core did with one server of a config. [serverId] is null when it was skipped. */
data class McpImportResult(
    val name: String,
    val serverId: String?,
    val problem: String?,
)

/**
 * What the app did after the import. A remote server is tested once and gets [Connected] or
 * [Failed]. A local server is only [Saved], because it runs only after the person confirms it.
 * [Skipped] is for a server the core did not save.
 */
sealed interface McpImportOutcome {
    /** The server answered with [toolCount] tools. */
    data class Connected(
        val toolCount: Int,
    ) : McpImportOutcome

    /** The connection test did not complete. */
    data object Failed : McpImportOutcome

    /** The server is saved and was not tested. */
    data object Saved : McpImportOutcome

    /** The server was not saved. The result row shows its problem. */
    data object Skipped : McpImportOutcome
}

/** One row of the Done step: a server, its result, and what the app did with it. */
data class McpImportedRow(
    val name: String,
    val outcome: McpImportOutcome,
    val problem: String?,
)
