package app.tether.share

import app.tether.core.generated.ProjectRuntime
import java.io.File
import java.io.InputStream

/** Resolves the selected project's real workspace through the core before copying a share. */
class CoreShareFileStore(
    databasePath: String,
    workspacesRoot: String,
) : ShareFileStore {
    private val local =
        LocalShareFileStore { projectId ->
            ProjectRuntime(databasePath, workspacesRoot).use { runtime ->
                val project = runtime.loadProject(projectId)
                File(project.root ?: workspacesRoot, project.path)
            }
        }

    override fun copyIntoInbox(
        projectId: String,
        name: String,
        open: () -> InputStream,
    ): String = local.copyIntoInbox(projectId, name, open)
}
