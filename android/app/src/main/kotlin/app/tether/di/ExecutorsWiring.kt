package app.tether.di

import app.tether.core.generated.CiRuntime
import app.tether.core.generated.ProjectRuntime
import app.tether.core.generated.SecretVault
import app.tether.core.generated.SessionRuntime
import app.tether.settings.executors.CoreExecutorsGateway
import app.tether.settings.executors.ExecutorsGateway
import app.tether.settings.executors.WorkspaceWorkflowWriter

/** Builds the executors gateway. Each runtime opens on its first call, off the main thread. */
internal fun createExecutorsGateway(
    databasePath: String,
    workspacesRoot: String,
    vault: SecretVault,
    sessionRuntime: Lazy<SessionRuntime>,
): ExecutorsGateway =
    CoreExecutorsGateway(
        sessionRuntime = sessionRuntime,
        ciRuntime = lazy { CiRuntime(databasePath, workspacesRoot, vault) },
        workflowWriter =
            WorkspaceWorkflowWriter(
                lazy { ProjectRuntime(databasePath, workspacesRoot) },
                workspacesRoot,
            ),
    )
