package app.tether.settings.mcp

import app.tether.core.generated.McpServerUpdateInput
import app.tether.core.generated.McpImportPreview as CoreImportPreview
import app.tether.core.generated.McpImportResult as CoreImportResult
import app.tether.core.generated.McpImportServer as CoreImportServer
import app.tether.core.generated.McpImportSlot as CoreImportSlot
import app.tether.core.generated.McpSecretUpdate as CoreSecretUpdate
import app.tether.core.generated.McpSignInStart as CoreSignInStart

/** Turns the UI update into the core record. A null value keeps the saved secret. */
internal fun McpServerUpdate.toCore(): McpServerUpdateInput =
    McpServerUpdateInput(
        id = id,
        name = name,
        url = url,
        command = command,
        args = args,
        headers = headers?.map { it.toCore() },
        env = env?.map { it.toCore() },
        urlSecrets = urlSecrets?.map { it.toCore() },
    )

private fun McpSecretUpdate.toCore(): CoreSecretUpdate = CoreSecretUpdate(name, value)

internal fun CoreImportPreview.toModel(): McpImportPreview =
    McpImportPreview(servers = servers.map { it.toModel() }, variables = variables)

private fun CoreImportServer.toModel(): McpImportServer =
    McpImportServer(
        name = name,
        transport = transport,
        address = address,
        headers = headers.map { it.toModel() },
        env = env.map { it.toModel() },
        urlSecrets = urlSecrets.map { it.toModel() },
        notes = notes,
        problem = problem,
    )

private fun CoreImportSlot.toModel(): McpImportSlot = McpImportSlot(name, prefix, needsValue)

internal fun CoreImportResult.toModel(): McpImportResult =
    McpImportResult(name = name, serverId = serverId, problem = problem)

/** Turns the core's sign-in start into the UI type. */
internal fun CoreSignInStart.toModel(): McpSignInStart =
    when (this) {
        is CoreSignInStart.Ready -> McpSignInStart.Ready(signInId, authorizeUrl)
        is CoreSignInStart.NeedsClientId -> McpSignInStart.NeedsClientId(host)
    }
