package app.tether.memory

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

class SkillUpkeepRunnerTest {
    @Test
    fun upkeep_runs_once_per_day_and_records_archived_count() =
        runTest {
            val gateway = FakeSkillsGateway().also { it.upkeepArchived = 2 }
            val store = FakeUpkeepStore()
            var now = 10_000L
            val runner = SkillUpkeepRunner(gateway, store, { now })

            runner.runIfDue()
            runner.runIfDue()

            assertEquals(10_000L, store.last)
            assertEquals(2, store.pending)
            now += 24L * 60L * 60L * 1000L
            runner.runIfDue()
            assertEquals(4, store.pending)
        }

    private class FakeUpkeepStore : SkillUpkeepNoticeStore {
        var last = 0L
        var pending = 0

        override fun lastRunMs(): Long = last

        override fun saveLastRunMs(nowMs: Long) {
            last = nowMs
        }

        override fun addArchived(count: Int) {
            pending += count
        }

        override fun consumeArchivedCount(): Int = pending.also { pending = 0 }
    }
}
