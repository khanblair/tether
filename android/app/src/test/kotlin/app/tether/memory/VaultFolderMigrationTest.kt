package app.tether.memory

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.file.Files

class VaultFolderMigrationTest {
    @get:Rule
    val temp = TemporaryFolder()

    private fun filesDir(): File = temp.root.resolve("files").apply { mkdirs() }

    private fun File.write(text: String): File {
        parentFile?.mkdirs()
        writeText(text)
        return this
    }

    private fun legacy(filesDir: File) = filesDir.resolve("vault")

    private fun target(filesDir: File) = filesDir.resolve("memory").resolve("vault")

    @Test
    fun copies_the_old_notes_into_the_agent_vault_and_removes_the_old_folder() {
        val files = filesDir()
        legacy(files).resolve("notes/a.md").write("# A")
        legacy(files).resolve("b.md").write("# B")

        migrateLegacyVault(files)

        assertEquals("# A", target(files).resolve("notes/a.md").readText())
        assertEquals("# B", target(files).resolve("b.md").readText())
        assertFalse(legacy(files).exists())
    }

    @Test
    fun keeps_a_different_existing_markdown_file_as_a_from_old_vault_copy() {
        val files = filesDir()
        target(files).resolve("a.md").write("agent version")
        legacy(files).resolve("a.md").write("app version")

        migrateLegacyVault(files)

        assertEquals("agent version", target(files).resolve("a.md").readText())
        assertEquals("app version", target(files).resolve("a.from-old-vault.md").readText())
        assertFalse(legacy(files).exists())
    }

    @Test
    fun skips_an_identical_existing_file_and_removes_the_old_one() {
        val files = filesDir()
        target(files).resolve("same.md").write("same text")
        legacy(files).resolve("same.md").write("same text")

        migrateLegacyVault(files)

        assertEquals("same text", target(files).resolve("same.md").readText())
        assertFalse(target(files).resolve("same.from-old-vault.md").exists())
        assertFalse(legacy(files).exists())
    }

    @Test
    fun keeps_a_different_non_markdown_file_in_the_old_folder() {
        val files = filesDir()
        target(files).resolve("data.json").write("new")
        legacy(files).resolve("data.json").write("old")

        migrateLegacyVault(files)

        assertEquals("new", target(files).resolve("data.json").readText())
        assertEquals("old", legacy(files).resolve("data.json").readText())
    }

    @Test
    fun running_it_again_changes_nothing() {
        val files = filesDir()
        legacy(files).resolve("a.md").write("# A")
        migrateLegacyVault(files)

        migrateLegacyVault(files)

        assertEquals("# A", target(files).resolve("a.md").readText())
        assertFalse(legacy(files).exists())
    }

    @Test
    fun does_nothing_when_there_is_no_old_folder() {
        val files = filesDir()

        migrateLegacyVault(files)

        assertFalse(legacy(files).exists())
        assertFalse(target(files).exists())
    }

    @Test
    fun ignores_a_symlink_and_leaves_it_in_place() {
        val files = filesDir()
        val outside = temp.root.resolve("outside.md").apply { writeText("outside") }
        legacy(files).mkdirs()
        Files.createSymbolicLink(legacy(files).resolve("link.md").toPath(), outside.toPath())

        migrateLegacyVault(files)

        assertTrue(Files.isSymbolicLink(legacy(files).resolve("link.md").toPath()))
        assertEquals("outside", outside.readText())
        assertFalse(target(files).resolve("link.md").exists())
    }

    @Test
    fun leaves_the_old_file_when_its_copy_fails() {
        val files = filesDir()
        // A regular file where the new folder needs a directory makes the copy fail.
        target(files).mkdirs()
        target(files).resolve("sub").write("blocks the folder")
        legacy(files).resolve("sub/a.md").write("# A")

        migrateLegacyVault(files)

        assertEquals("# A", legacy(files).resolve("sub/a.md").readText())
        assertEquals("blocks the folder", target(files).resolve("sub").readText())
    }
}
