package app.tether.storage.projects

import app.tether.storage.DeleteFiles
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.isConfirmed
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ProjectsStorageModelTest {
    private fun project(
        name: String,
        id: String = "id-$name",
        filesBytes: Long = 0L,
    ) = ProjectStorage(
        projectId = id,
        name = name,
        filesBytes = filesBytes,
        sessionCount = 1L,
        historyBytes = 0L,
        inPrivateStorage = true,
    )

    @Test
    fun projects_sort_by_total_size_largest_first() {
        val small = project("small", filesBytes = 5L)
        val big = project("big", filesBytes = 50L)
        val sorted = sortedBySize(listOf(small, big))

        assertEquals(listOf("big", "small"), sorted.map { it.name })
    }

    @Test
    fun keeping_the_files_needs_no_typed_name() {
        assertNull(requiredConfirmation(project("Alpha"), DeleteFiles.Keep))
    }

    @Test
    fun deleting_needs_the_exact_project_name_typed() {
        val required = requiredConfirmation(project("Alpha"), DeleteFiles.Delete)

        assertEquals("Alpha", required)
        assertTrue(isConfirmed(" Alpha ", required))
        assertFalse(isConfirmed("alpha", required))
        assertFalse(isConfirmed("", required))
    }

    @Test
    fun a_blank_name_falls_back_to_the_project_id() {
        val blank = project("  ", id = "id-blank")
        assertEquals("id-blank", requiredConfirmation(blank, DeleteFiles.Delete))
    }

    @Test
    fun a_busy_failure_has_its_own_text_and_anything_else_is_other() {
        assertEquals(
            ProjectDeleteFailure.Busy,
            deleteFailureOf(StorageFailureException(StorageFailure.Busy)),
        )
        assertEquals(
            ProjectDeleteFailure.Other,
            deleteFailureOf(StorageFailureException(StorageFailure.Unavailable)),
        )
        assertEquals(ProjectDeleteFailure.Other, deleteFailureOf(IllegalStateException()))
        assertEquals(ProjectDeleteFailure.Other, deleteFailureOf(null))
    }

    @Test
    fun each_sheet_step_means_one_files_choice() {
        assertNull(filesFor(ProjectSheetStep.Actions))
        assertEquals(DeleteFiles.Keep, filesFor(ProjectSheetStep.ConfirmKeep))
        assertEquals(DeleteFiles.Delete, filesFor(ProjectSheetStep.ConfirmDelete))
    }

    @Test
    fun session_counts_stay_in_the_int_range() {
        assertEquals(0, sessionCountInt(0L))
        assertEquals(0, sessionCountInt(-3L))
        assertEquals(7, sessionCountInt(7L))
        assertEquals(Int.MAX_VALUE, sessionCountInt(Long.MAX_VALUE))
    }
}
