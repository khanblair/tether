package app.tether.settings.mcp

/** One call to [FakeMcpGateway.setTool], with the approval as the core receives it. */
data class ToolCall(
    val serverId: String,
    val tool: String,
    val enabled: Boolean,
    val approval: String,
)

/**
 * One call to [FakeMcpGateway.add]. The header and placeholder values are kept to prove they reach
 * the gateway. They never go into [FakeMcpGateway.calls].
 */
data class AddRequest(
    val name: String,
    val url: String,
    val headers: List<Pair<String, String>>,
    val urlSecrets: List<Pair<String, String>> = emptyList(),
)

/** One call to [FakeMcpGateway.signInBegin]. The client secret is never kept. */
data class SignInBeginRequest(
    val serverId: String,
    val clientId: String?,
)

/** One stdio add request. Environment values use a redacting entry type. */
data class AddStdioRequest(
    val name: String,
    val command: String,
    val args: List<String>,
    val environment: List<McpEnvironmentEntry>,
)

/**
 * One call to [FakeMcpGateway.importConfig]. The pasted text and the typed values are kept to
 * prove they reach the gateway. [toString] never shows them.
 */
class ConfigImportRequest(
    val text: String,
    val values: List<McpEnvironmentEntry>,
) {
    override fun toString(): String = "ConfigImportRequest(text=<hidden>, values=<hidden>)"
}

/** A gateway for unit tests. It keeps servers in memory and records every call. */
class FakeMcpGateway : McpGateway {
    /** The servers the fake returns. Tests change this to simulate the core saving a change. */
    val serverList = mutableListOf<McpServer>()

    /** Every call by name, in order. */
    val calls = mutableListOf<String>()

    /** Every tool change, in order. */
    val toolCalls = mutableListOf<ToolCall>()

    /** Every add request, in order. */
    val addRequests = mutableListOf<AddRequest>()

    /** Every stdio server add request. */
    val addStdioRequests = mutableListOf<AddStdioRequest>()

    /** Every update, in order. [McpServerUpdate] hides its values in toString. */
    val updateRequests = mutableListOf<McpServerUpdate>()

    /** Throws this from the next call of any kind, then clears itself. */
    var failNext: Exception? = null

    /** Throws this from the next [test] call only, so a save can succeed and its test fail. */
    var failTest: Exception? = null

    /** The tool count [test] returns. */
    var testToolCount: Int = DEFAULT_TOOL_COUNT

    /** The id [add] returns. */
    var nextId: String = DEFAULT_ID

    /** Every config import, in order. */
    val importRequests = mutableListOf<ConfigImportRequest>()

    /** The preview [previewConfig] returns. */
    var previewResult: McpImportPreview = McpImportPreview(emptyList(), emptyList())

    /** The rows [importConfig] returns. */
    var importResults: List<McpImportResult> = emptyList()

    /** Server ids whose [test] call fails. Other ids still connect. */
    val failingTestIds = mutableSetOf<String>()

    /** The count returned by the next stdio or HTTPS test. */
    var confirmationCommand: String? = null

    /** Every sign-in start, in order. Only the server id and the client id are kept. */
    val signInBegins = mutableListOf<SignInBeginRequest>()

    /** Every sign-in id passed to [signInWait], in order. */
    val signInWaits = mutableListOf<String>()

    /** Every sign-in id passed to [signInCancel], in order. */
    val signInCancels = mutableListOf<String>()

    /** Every server id passed to [signOut], in order. */
    val signOuts = mutableListOf<String>()

    /** The result [signInBegin] returns. */
    var signInStart: McpSignInStart =
        McpSignInStart.Ready("sign-in-1", "https://login.example.test/authorize")

    /** Thrown by [signInBegin] when set. */
    var signInBeginFailure: McpFailure? = null

    /** Thrown by [signInWait] when set, after any wait on [waitGate]. */
    var signInWaitFailure: McpFailure? = null

    /** When true, [signInWait] blocks on [waitGate] until [signInCancel] or a release. */
    var blockSignInWait: Boolean = false

    /** The gate a blocked [signInWait] waits on. [signInCancel] releases one permit. */
    val waitGate = java.util.concurrent.Semaphore(0)

    private fun record(call: String) {
        calls += call
        failNext?.let {
            failNext = null
            throw it
        }
    }

    override fun servers(): List<McpServer> {
        record("servers")
        return serverList.toList()
    }

    override fun add(
        name: String,
        url: String,
        headers: List<McpHeader>,
        urlSecrets: List<McpUrlSecret>,
    ): String {
        record("add")
        addRequests +=
            AddRequest(
                name,
                url,
                headers.map { it.name to it.value },
                urlSecrets.map { it.name to it.value },
            )
        return nextId
    }

    override fun update(update: McpServerUpdate) {
        record("update:${update.id}")
        updateRequests += update
        serverList.replaceAll {
            if (it.id == update.id) it.copy(name = update.name, url = update.url ?: it.url) else it
        }
    }

    override fun addStdio(
        name: String,
        command: String,
        args: List<String>,
        environment: List<McpEnvironmentEntry>,
    ): String {
        record("addStdio")
        addStdioRequests += AddStdioRequest(name, command, args, environment)
        return nextId
    }

    override fun remove(id: String) {
        record("remove:$id")
        serverList.removeAll { it.id == id }
    }

    override fun setEnabled(
        id: String,
        enabled: Boolean,
    ) {
        record("setEnabled:$id:$enabled")
        serverList.replaceAll { if (it.id == id) it.copy(enabled = enabled) else it }
    }

    override fun setTool(
        serverId: String,
        tool: String,
        enabled: Boolean,
        approval: McpApproval,
    ) {
        record("setTool:$serverId:$tool")
        toolCalls += ToolCall(serverId, tool, enabled, approval.wire)
        serverList.replaceAll { server ->
            if (server.id != serverId) {
                server
            } else {
                server.copy(
                    tools =
                        server.tools.map {
                            if (it.name ==
                                tool
                            ) {
                                it.copy(enabled = enabled, approval = approval)
                            } else {
                                it
                            }
                        },
                )
            }
        }
    }

    override fun refreshTools(
        id: String,
        confirmedCommand: String,
    ) {
        record("refreshTools:$id")
    }

    override fun test(
        id: String,
        confirmedCommand: String,
    ): Int {
        record("test:$id")
        failTest?.let {
            failTest = null
            throw it
        }
        if (id in failingTestIds) throw McpFailure(McpProblem.TestFailed)
        this.confirmationCommand?.let { command ->
            if (confirmedCommand != command) throw McpConfirmationRequired(command)
        }
        return testToolCount
    }

    override fun previewConfig(text: String): McpImportPreview {
        record("previewConfig")
        return previewResult
    }

    override fun importConfig(
        text: String,
        values: List<McpEnvironmentEntry>,
    ): List<McpImportResult> {
        record("importConfig")
        importRequests += ConfigImportRequest(text, values)
        return importResults
    }

    override fun signInBegin(
        serverId: String,
        clientId: String?,
        clientSecret: String?,
    ): McpSignInStart {
        record("signInBegin:$serverId")
        signInBegins += SignInBeginRequest(serverId, clientId)
        signInBeginFailure?.let { throw it }
        return signInStart
    }

    override fun signInWait(signInId: String) {
        record("signInWait:$signInId")
        signInWaits += signInId
        if (blockSignInWait) {
            waitGate.acquire()
            throw McpFailure(McpProblem.SignInCancelled)
        }
        signInWaitFailure?.let { throw it }
    }

    override fun signInCancel(signInId: String) {
        record("signInCancel:$signInId")
        signInCancels += signInId
        waitGate.release()
    }

    override fun signOut(serverId: String) {
        record("signOut:$serverId")
        signOuts += serverId
    }

    companion object {
        /** The tool count a test reports unless a test changes it. */
        const val DEFAULT_TOOL_COUNT = 3

        /** The id a new server gets unless a test changes it. */
        const val DEFAULT_ID = "docs-search"
    }
}

/** A saved server for tests, with one tool that asks before it runs. */
fun sampleServer(
    id: String = FakeMcpGateway.DEFAULT_ID,
    enabled: Boolean = true,
    tools: List<McpTool> =
        listOf(McpTool("search_docs", "Search the docs.", true, McpApproval.Ask)),
): McpServer =
    McpServer(
        id = id,
        name = id,
        url = "https://mcp.example.com/docs",
        enabled = enabled,
        status = if (enabled) McpStatus.Connected else McpStatus.Disabled,
        headerNames = listOf("Authorization"),
        tools = tools,
    )
