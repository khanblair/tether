package app.tether.storage.backup

import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset

class BackupModelsTest {
    @Test
    fun the_file_name_uses_the_day_in_the_given_zone() {
        val midnightUtc = Instant.parse("2026-12-03T00:00:00Z").toEpochMilli()
        assertEquals(
            "tether-backup-2026-12-03.tetherbackup",
            backupFileName(midnightUtc, ZoneOffset.UTC),
        )
    }

    @Test
    fun the_day_is_the_one_in_the_app_zone_not_utc() {
        // 23:30 UTC on Dec 2 is 02:30 on Dec 3 in Kampala (UTC+3).
        val lateUtc = Instant.parse("2026-12-02T23:30:00Z").toEpochMilli()
        assertEquals(
            "tether-backup-2026-12-03.tetherbackup",
            backupFileName(lateUtc, ZoneId.of("Africa/Kampala")),
        )
    }
}
