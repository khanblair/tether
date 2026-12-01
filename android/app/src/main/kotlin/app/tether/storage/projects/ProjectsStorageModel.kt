package app.tether.storage.projects

import app.tether.storage.DeleteFiles
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageGateway

/**
 * The project sheet step. ConfirmKeep removes from Tether; ConfirmDelete deletes the files.
 * ArchiveToFile and RestoreFromFile open their own sheets, which handle their own state.
 */
enum class ProjectSheetStep { Actions, ConfirmKeep, ConfirmDelete, ArchiveToFile, RestoreFromFile }

/** Why a delete failed. [Busy] means a session runs in the project. */
enum class ProjectDeleteFailure { Busy, Other }

/** What the projects screen shows. [projects] is null until the first read. */
data class ProjectsStorageState(
    val projects: List<ProjectStorage>? = null,
    val loadFailed: Boolean = false,
    val selected: ProjectStorage? = null,
    val step: ProjectSheetStep = ProjectSheetStep.Actions,
    val busyProjectId: String? = null,
    val failure: ProjectDeleteFailure? = null,
)

/** The projects with the largest total first. */
fun sortedBySize(projects: List<ProjectStorage>): List<ProjectStorage> =
    projects.sortedByDescending { it.totalBytes }

/**
 * The name the user must type before the delete runs. Keeping the files needs no typing. A blank
 * name falls back to the project id, so a delete is never confirmed by an empty line.
 */
fun requiredConfirmation(
    project: ProjectStorage,
    files: DeleteFiles,
): String? =
    when (files) {
        DeleteFiles.Keep -> null
        DeleteFiles.Delete -> project.name.trim().ifEmpty { project.projectId }
    }

/** The files choice that a sheet step means. Steps without a delete choice give null. */
fun filesFor(step: ProjectSheetStep): DeleteFiles? =
    when (step) {
        ProjectSheetStep.Actions -> null
        ProjectSheetStep.ConfirmKeep -> DeleteFiles.Keep
        ProjectSheetStep.ConfirmDelete -> DeleteFiles.Delete
        ProjectSheetStep.ArchiveToFile, ProjectSheetStep.RestoreFromFile -> null
    }

/** Maps a failed storage call to the failure the sheet shows. Only Busy has its own text. */
fun deleteFailureOf(error: Throwable?): ProjectDeleteFailure =
    if (error is StorageFailureException && error.failure == StorageFailure.Busy) {
        ProjectDeleteFailure.Busy
    } else {
        ProjectDeleteFailure.Other
    }

/** The session count as an Int for plural text. Counts above the Int range are capped. */
fun sessionCountInt(count: Long): Int = count.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()

/** Reads the projects, sorted, through [gateway]. Used by the view model and the startup check. */
internal fun StorageGateway.sortedProjects(): List<ProjectStorage> = sortedBySize(projects())
