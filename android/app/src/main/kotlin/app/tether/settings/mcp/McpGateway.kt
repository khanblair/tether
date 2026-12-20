package app.tether.settings.mcp

import app.tether.core.generated.McpEnvEntryInput
import app.tether.core.generated.McpHeaderInput
import app.tether.core.generated.McpRuntime
import app.tether.core.generated.McpRuntimeException
import app.tether.core.generated.McpUrlSecretInput

/**
 * What the MCP screens need from the Rust core. Every call blocks, so callers run it off the main
 * thread. A fake implements this in unit tests, so no test loads the native library.
 */
interface McpGateway {
    /** Every saved server, with its cached tools. Header values are never included. */
    fun servers(): List<McpServer>

    /**
     * Saves a server, its headers, and its address placeholder values, and returns the new
     * server's id.
     */
    fun add(
        name: String,
        url: String,
        headers: List<McpHeader>,
        urlSecrets: List<McpUrlSecret>,
    ): String

    /**
     * Saves changes to a saved server. A null group in [update] is left alone. Values that are
     * null keep the saved value.
     */
    fun update(update: McpServerUpdate)

    /** Saves a stdio server and its secret environment values, returning its id. */
    fun addStdio(
        name: String,
        command: String,
        args: List<String>,
        environment: List<McpEnvironmentEntry>,
    ): String

    /** Removes a server, its tools, and its saved headers. */
    fun remove(id: String)

    /** Turns one server on or off. */
    fun setEnabled(
        id: String,
        enabled: Boolean,
    )

    /** Saves one tool's enabled flag and approval. [approval] is sent as "ask" or "auto". */
    fun setTool(
        serverId: String,
        tool: String,
        enabled: Boolean,
        approval: McpApproval,
    )

    /** Reads the server's tool list again and caches it. */
    fun refreshTools(
        id: String,
        confirmedCommand: String,
    )

    /** Connects to the server and returns how many tools it advertises. */
    fun test(
        id: String,
        confirmedCommand: String,
    ): Int

    /**
     * Starts an OAuth sign-in for a saved server. [clientId] and [clientSecret] are set only
     * after the core asked for them with [McpSignInStart.NeedsClientId].
     */
    fun signInBegin(
        serverId: String,
        clientId: String?,
        clientSecret: String?,
    ): McpSignInStart

    /**
     * Waits for the browser to return, exchanges the code, and saves the tokens. It blocks for up
     * to ten minutes and returns when the sign-in ends. A failed or cancelled sign-in throws
     * [McpFailure].
     */
    fun signInWait(signInId: String)

    /** Stops a sign-in that is waiting. [signInWait] then throws. */
    fun signInCancel(signInId: String)

    /** Removes the saved tokens of a server and revokes them when the service allows it. */
    fun signOut(serverId: String)

    /**
     * Parses a pasted MCP config on the device and returns what it would import. A literal key
     * in [text] is never part of the result.
     */
    fun previewConfig(text: String): McpImportPreview

    /**
     * Imports every valid server in [text]. [values] holds one typed value per placeholder name.
     * A literal key in [text] goes straight to the secret store.
     */
    fun importConfig(
        text: String,
        values: List<McpEnvironmentEntry>,
    ): List<McpImportResult>
}

/**
 * The real gateway. It forwards each call to the UniFFI [McpRuntime] and turns each core error
 * into an [McpFailure]. The runtime opens on the first call, which runs off the main thread.
 */
class CoreMcpGateway(
    private val runtime: Lazy<McpRuntime>,
) : McpGateway {
    private val core: McpRuntime by runtime

    override fun servers(): List<McpServer> =
        guard { core.listMcpServers().map { it.toMcpServer() } }

    override fun add(
        name: String,
        url: String,
        headers: List<McpHeader>,
        urlSecrets: List<McpUrlSecret>,
    ): String =
        guard {
            core.addMcpServer(
                name,
                url,
                headers.map { McpHeaderInput(it.name, it.value) },
                urlSecrets.map { McpUrlSecretInput(it.name, it.value) },
            )
        }

    override fun update(update: McpServerUpdate) = guard { core.updateMcpServer(update.toCore()) }

    override fun signInBegin(
        serverId: String,
        clientId: String?,
        clientSecret: String?,
    ): McpSignInStart = guard { core.beginMcpSignIn(serverId, clientId, clientSecret).toModel() }

    override fun signInWait(signInId: String) = guard { core.waitMcpSignIn(signInId) }

    override fun signInCancel(signInId: String) = guard { core.cancelMcpSignIn(signInId) }

    override fun signOut(serverId: String) = guard { core.signOutMcpServer(serverId) }

    override fun previewConfig(text: String): McpImportPreview =
        guard { core.previewMcpConfig(text).toModel() }

    override fun importConfig(
        text: String,
        values: List<McpEnvironmentEntry>,
    ): List<McpImportResult> =
        guard {
            core
                .importMcpConfig(text, values.map { McpEnvEntryInput(it.name, it.value) })
                .map { it.toModel() }
        }

    override fun addStdio(
        name: String,
        command: String,
        args: List<String>,
        environment: List<McpEnvironmentEntry>,
    ): String =
        guard {
            core.addStdioMcpServer(
                name,
                command,
                args,
                environment.map { McpEnvEntryInput(it.name, it.value) },
            )
        }

    override fun remove(id: String) = guard { core.removeMcpServer(id) }

    override fun setEnabled(
        id: String,
        enabled: Boolean,
    ) = guard { core.setMcpServerEnabled(id, enabled) }

    override fun setTool(
        serverId: String,
        tool: String,
        enabled: Boolean,
        approval: McpApproval,
    ) = guard { core.setMcpTool(serverId, tool, enabled, approval.wire) }

    override fun refreshTools(
        id: String,
        confirmedCommand: String,
    ) = guard { core.refreshMcpTools(id, confirmedCommand) }

    override fun test(
        id: String,
        confirmedCommand: String,
    ): Int = guard { core.testMcpServer(id, confirmedCommand).toInt() }

    /**
     * Runs one core call. The core error is kept as a cause, while the user-facing problem uses a
     * fixed message that cannot repeat a header value.
     */
    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (failure: McpRuntimeException.ConfirmationRequired) {
            throw McpConfirmationRequired(failure.command, failure)
        } catch (failure: McpRuntimeException) {
            throw McpFailure(failure.problem(), failure)
        }
}
