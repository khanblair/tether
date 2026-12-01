package app.tether.settings

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** A storage source whose clear result the test sets. */
private class CacheStorage(
    var result: CacheClearResult = CacheClearResult(freedBytes = 20L, failed = false),
) : StorageSource {
    var clears = 0

    override fun usage(): StorageUsage = StorageUsage(1L, 2L, 3L, 4L)

    override fun clearUpdateCache(): Boolean = !result.failed

    override fun clearCaches(): CacheClearResult {
        clears++
        return result
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class DataViewModelCacheTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun a_successful_clear_reports_the_freed_bytes_and_runs_done() {
        val storage = CacheStorage()
        val freed = mutableListOf<Long>()
        var done = 0
        val vm = DataViewModel(storage, onCacheCleared = { freed += it }, io = dispatcher)
        dispatcher.scheduler.advanceUntilIdle()

        vm.clearCaches(onDone = { done++ })
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(1, storage.clears)
        assertEquals(listOf(20L), freed)
        assertEquals(1, done)
        assertEquals(20L, vm.state.value.clearedBytes)
        assertFalse(vm.state.value.cacheFailed)
        assertFalse(vm.state.value.clearing)
    }

    @Test
    fun a_failed_clear_shows_the_failure_and_reports_nothing() {
        val storage = CacheStorage(CacheClearResult(freedBytes = 5L, failed = true))
        val freed = mutableListOf<Long>()
        var done = 0
        val vm = DataViewModel(storage, onCacheCleared = { freed += it }, io = dispatcher)
        dispatcher.scheduler.advanceUntilIdle()

        vm.clearCaches(onDone = { done++ })
        dispatcher.scheduler.advanceUntilIdle()

        assertTrue(vm.state.value.cacheFailed)
        assertTrue(freed.isEmpty())
        assertEquals(0, done)
    }
}
