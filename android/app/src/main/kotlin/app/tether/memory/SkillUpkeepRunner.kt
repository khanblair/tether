package app.tether.memory

import android.content.SharedPreferences
import android.util.Log
import androidx.core.content.edit
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** One small persistence boundary for the daily upkeep guard and its next-screen notice. */
interface SkillUpkeepNoticeStore {
    fun lastRunMs(): Long

    fun saveLastRunMs(nowMs: Long)

    fun addArchived(count: Int)

    fun consumeArchivedCount(): Int
}

/** SharedPreferences-backed store; only counters and timestamps are persisted. */
class PrefsSkillUpkeepNoticeStore(
    private val preferences: SharedPreferences,
) : SkillUpkeepNoticeStore {
    override fun lastRunMs(): Long = preferences.getLong(KEY_LAST_RUN, 0L)

    override fun saveLastRunMs(nowMs: Long) {
        preferences.edit { putLong(KEY_LAST_RUN, nowMs) }
    }

    override fun addArchived(count: Int) {
        if (count > 0) {
            preferences.edit { putInt(KEY_ARCHIVED, archived() + count) }
        }
    }

    override fun consumeArchivedCount(): Int {
        val count = archived()
        preferences.edit { remove(KEY_ARCHIVED) }
        return count
    }

    private fun archived(): Int = preferences.getInt(KEY_ARCHIVED, 0)

    private companion object {
        const val KEY_LAST_RUN = "last_run_ms"
        const val KEY_ARCHIVED = "archived_count"
    }
}

/** Runs prune-only upkeep at most once per day. Failures are intentionally silent. */
class SkillUpkeepRunner(
    private val gateway: SkillsGateway,
    private val store: SkillUpkeepNoticeStore,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
    private val io: CoroutineDispatcher = Dispatchers.IO,
) {
    suspend fun runIfDue() {
        val now = nowMs()
        val last = store.lastRunMs()
        if (last > 0L && now - last < DAY_MS) return
        withContext(io) {
            runCatching { gateway.runUpkeep(now) }
                .onSuccess { archived -> store.addArchived(archived) }
                .onFailure {
                    Log.d(TAG, "skill upkeep skipped: ${it.javaClass.simpleName}")
                }.also { store.saveLastRunMs(now) }
        }
    }

    private companion object {
        const val DAY_MS = 24L * 60L * 60L * 1000L
        const val TAG = "TetherSkills"
    }
}
