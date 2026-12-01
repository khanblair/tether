package app.tether.settings

import app.tether.workspace.WorkspaceDataPaths
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNoException
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption

class StorageUsageTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun a_folder_size_is_the_sum_of_every_file_under_it() {
        val folder = temporary.newFolder("workspaces")
        File(folder, "a.txt").writeBytes(ByteArray(10))
        File(folder.resolve("nested").apply { mkdirs() }, "b.txt").writeBytes(ByteArray(5))

        assertEquals(15L, directorySize(folder))
    }

    @Test
    fun a_missing_path_is_zero_bytes() {
        assertEquals(0L, directorySize(File(temporary.root, "missing")))
    }

    @Test
    fun the_database_size_counts_its_write_ahead_log_and_shared_memory() {
        val database = File(temporary.root, "tether.db").apply { writeBytes(ByteArray(100)) }
        File(temporary.root, "tether.db-wal").writeBytes(ByteArray(20))
        File(temporary.root, "tether.db-shm").writeBytes(ByteArray(3))
        val source = source(databaseFile = database)

        assertEquals(123L, source.usage().database)
    }

    @Test
    fun clearing_the_update_cache_removes_its_contents_and_keeps_the_folder() {
        val cache = temporary.newFolder("updates")
        File(cache, "app.apk").writeBytes(ByteArray(8))
        File(cache.resolve("partial").apply { mkdirs() }, "x").writeBytes(ByteArray(1))
        val source = source(updateCache = cache)

        val cleared = source.clearUpdateCache()

        assertTrue(cleared)
        assertTrue(cache.isDirectory)
        assertEquals(0, cache.listFiles().orEmpty().size)
        assertEquals(0L, source.usage().updateCache)
    }

    @Test
    fun the_app_data_total_leaves_out_the_update_cache() {
        val usage =
            StorageUsage(database = 1L, workspaces = 2L, checkpointBlobs = 4L, updateCache = 100L)

        assertEquals(7L, usage.appData)
        assertFalse(usage.appData == 107L)
    }

    @Test
    fun data_locations_keep_paths_without_reading_secret_values() {
        val paths =
            WorkspaceDataPaths(
                projects = "/private/projects",
                database = "/private/db/tether.db",
                secrets = "/private/secrets",
                checkpoints = "/private/blobs",
                memory = "/private/memory",
                skills = "/private/skills",
                vault = "/private/vault",
                crashReport = "/private/crash/last.txt",
            )
        val rows = dataLocations(paths, StorageUsage(1L, 2L, 3L, 4L))
        val secrets = rows.single { it.kind == DataLocationKind.Secrets }

        assertEquals("/private/secrets", secrets.path)
        assertFalse(rows.toString().contains("secret-value"))
    }

    @Test
    fun the_vault_inside_memory_is_counted_once_and_memory_keeps_only_the_notes() {
        val memory = temporary.newFolder("memory")
        File(memory, "MEMORY.md").writeBytes(ByteArray(10))
        val vault = File(memory, "vault").apply { mkdirs() }
        File(vault, "a.md").writeBytes(ByteArray(20))

        val usage = source(memory = memory, vault = vault).usage()

        assertEquals(10L, usage.memory)
        assertEquals(20L, usage.vault)
        assertEquals(30L, usage.memory + usage.vault)
    }

    @Test
    fun linux_runtimes_and_staging_folders_are_measured_and_missing_ones_count_zero() {
        val linux = temporary.newFolder("linux")
        File(linux, "rootfs").writeBytes(ByteArray(7))
        val exports = temporary.newFolder("exports")
        File(exports, "project.zip").writeBytes(ByteArray(5))
        val missingRuntimes = File(temporary.root, "runtimes")
        val missingCamera = File(temporary.root, "camera")

        val usage =
            source(
                linux = linux,
                runtimes = missingRuntimes,
                stagingCaches = listOf(exports, missingCamera),
            ).usage()

        assertEquals(7L, usage.linux)
        assertEquals(0L, usage.runtimes)
        assertEquals(5L, usage.stagingCaches)
    }

    @Test
    fun the_total_adds_the_rebuildable_folders_to_the_app_data() {
        val usage =
            StorageUsage(
                database = 1L,
                workspaces = 2L,
                checkpointBlobs = 4L,
                updateCache = 100L,
                linux = 1000L,
                runtimes = 10_000L,
                stagingCaches = 50L,
            )

        assertEquals(7L, usage.appData)
        assertEquals(11_157L, usage.total)
    }

    @Test
    fun clear_caches_frees_the_bytes_and_keeps_every_folder() {
        val updates = temporary.newFolder("updates")
        File(updates, "app.apk").writeBytes(ByteArray(8))
        val camera = temporary.newFolder("camera")
        File(camera, "photo.jpg").writeBytes(ByteArray(12))
        val source = source(updateCache = updates, stagingCaches = listOf(camera))

        val result = source.clearCaches()

        assertEquals(CacheClearResult(freedBytes = 20L, failed = false), result)
        assertTrue(updates.isDirectory)
        assertTrue(camera.isDirectory)
        assertEquals(0L, source.usage().stagingCaches + source.usage().updateCache)
    }

    @Test
    fun a_symbolic_link_is_not_followed_when_sizing_or_clearing() {
        val outside = temporary.newFolder("outside")
        File(outside, "secret.bin").writeBytes(ByteArray(1000))
        val tree = temporary.newFolder("tree")
        File(tree, "own.bin").writeBytes(ByteArray(3))
        val link = tree.toPath().resolve("link")
        try {
            Files.createSymbolicLink(link, outside.toPath())
        } catch (error: UnsupportedOperationException) {
            assumeNoException(error)
        } catch (error: IOException) {
            assumeNoException(error)
        }

        assertEquals(3L, directorySize(tree))

        val cleared = source(updateCache = tree).clearUpdateCache()

        assertTrue(cleared)
        assertTrue(File(outside, "secret.bin").exists())
        assertFalse(Files.exists(link, LinkOption.NOFOLLOW_LINKS))
    }

    private fun source(
        databaseFile: File = File(temporary.root, "tether.db"),
        updateCache: File = File(temporary.root, "updates"),
        memory: File? = null,
        vault: File? = null,
        linux: File? = null,
        runtimes: File? = null,
        stagingCaches: List<File> = emptyList(),
    ) = FileStorageSource(
        databaseFile = databaseFile,
        workspaces = File(temporary.root, "workspaces"),
        checkpointBlobs = File(temporary.root, "blobs"),
        updateCache = updateCache,
        memory = memory,
        vault = vault,
        linux = linux,
        runtimes = runtimes,
        stagingCaches = stagingCaches,
    )
}
