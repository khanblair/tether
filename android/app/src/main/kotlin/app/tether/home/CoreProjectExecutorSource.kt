package app.tether.home

import app.tether.core.generated.ExecutorView
import app.tether.core.generated.ProjectRuntime

/** Reads the same effective project executor setting used when a session is started. */
class CoreProjectExecutorSource(
    private val runtime: Lazy<ProjectRuntime>,
) : ProjectExecutorSource {
    override fun executor(projectId: String): ProjectExecutor? =
        runCatching {
            when (
                runtime.value.effectiveConfig(projectId).executorDefault
            ) {
                ExecutorView.SANDBOX -> ProjectExecutor.Sandbox
                ExecutorView.LINUX -> ProjectExecutor.Linux
                ExecutorView.CI -> ProjectExecutor.Ci
            }
        }.getOrNull()
}
