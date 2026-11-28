package app.tether.memory

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class VaultSyncPathTest {
    @Test
    fun a_file_at_the_root_has_no_folders() {
        assertEquals(
            FolderPath(folders = emptyList(), name = "index.md"),
            splitFolderPath("index.md"),
        )
    }

    @Test
    fun a_nested_path_splits_into_folders_and_a_file_name() {
        assertEquals(
            FolderPath(folders = listOf("notes", "deep"), name = "auth.md"),
            splitFolderPath("notes/deep/auth.md"),
        )
    }

    @Test
    fun an_empty_path_is_rejected() {
        assertNull(splitFolderPath(""))
    }

    @Test
    fun an_absolute_path_is_rejected() {
        assertNull(splitFolderPath("/notes/auth.md"))
    }

    @Test
    fun a_parent_segment_is_rejected() {
        assertNull(splitFolderPath("notes/../secret.md"))
        assertNull(splitFolderPath("../secret.md"))
    }

    @Test
    fun a_current_folder_segment_is_rejected() {
        assertNull(splitFolderPath("notes/./auth.md"))
    }

    @Test
    fun empty_segments_are_rejected() {
        assertNull(splitFolderPath("notes//auth.md"))
        assertNull(splitFolderPath("notes/"))
    }
}
