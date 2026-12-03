package app.tether.home

import androidx.compose.runtime.Immutable

/** One project in the Projects list. Times are epoch milliseconds. */
@Immutable
data class ProjectSummary(
    val id: String,
    val name: String,
    val branch: String,
    val uncommitted: Int,
    val lastActivityAt: Long,
    val running: Boolean,
    val executor: ProjectExecutor? = null,
    /** False when the project folder is not a Git repository. */
    val hasRepository: Boolean = true,
)

/** The value shown when a project source could not read a fact. */
const val UNKNOWN_PROJECT_VALUE = "—"

/** The executor selected for work in a project. */
enum class ProjectExecutor { Sandbox, Ci, Linux }
