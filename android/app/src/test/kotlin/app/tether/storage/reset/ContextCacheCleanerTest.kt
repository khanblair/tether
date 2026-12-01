package app.tether.storage.reset

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.nio.file.Files

class ContextCacheCleanerTest {
    @get:Rule
    val temp = TemporaryFolder()

    @Test
    fun clears_the_cache_and_the_extra_folders_but_keeps_the_folders() {
        val cache = temp.newFolder("cache")
        val webview = temp.newFolder("app_webview")
        cache.resolve("a.bin").writeBytes(ByteArray(10))
        cache
            .resolve("sub")
            .apply { mkdirs() }
            .resolve("b.bin")
            .writeBytes(ByteArray(20))
        webview
            .resolve("Default")
            .apply { mkdirs() }
            .resolve("c.bin")
            .writeBytes(ByteArray(30))

        val freed = ContextCacheCleaner(cache, listOf(webview)).clear()

        assertEquals(60L, freed)
        assertTrue(cache.isDirectory && cache.listFiles().orEmpty().isEmpty())
        assertTrue(webview.isDirectory && webview.listFiles().orEmpty().isEmpty())
    }

    @Test
    fun a_missing_extra_folder_is_not_an_error() {
        val cache = temp.newFolder("cache")
        val freed = ContextCacheCleaner(cache, listOf(temp.root.resolve("none"))).clear()
        assertEquals(0L, freed)
    }

    @Test
    fun a_link_to_a_folder_outside_is_not_followed() {
        val cache = temp.newFolder("cache")
        val outside = temp.newFolder("outside")
        val keep = outside.resolve("keep.txt").apply { writeText("keep") }
        val link = cache.toPath().resolve("link")
        val made = runCatching { Files.createSymbolicLink(link, outside.toPath()) }.isSuccess
        assumeTrue("symbolic links are not available here", made)

        ContextCacheCleaner(cache).clear()

        assertTrue(keep.exists())
        assertTrue(cache.listFiles().orEmpty().isEmpty())
    }
}
