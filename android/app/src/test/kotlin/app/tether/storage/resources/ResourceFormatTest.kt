package app.tether.storage.resources

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ResourceFormatTest {
    private val kib = 1024L
    private val mib = kib * 1024L
    private val gib = mib * 1024L

    @Test
    fun small_counts_stay_in_whole_bytes() {
        assertEquals(ByteCount("0", ByteUnit.Bytes), formatByteCount(0L))
        assertEquals(ByteCount("1023", ByteUnit.Bytes), formatByteCount(1023L))
    }

    @Test
    fun kilobytes_megabytes_and_gigabytes_get_one_decimal() {
        assertEquals(ByteCount("1.5", ByteUnit.Kilobytes), formatByteCount(kib + kib / 2))
        assertEquals(ByteCount("5.0", ByteUnit.Megabytes), formatByteCount(5L * mib))
        assertEquals(ByteCount("2.0", ByteUnit.Gigabytes), formatByteCount(2L * gib))
    }

    @Test
    fun a_cpu_time_splits_into_minutes_and_seconds_rounding_down() {
        assertEquals(CpuTime(minutes = 2L, seconds = 5L), cpuTimeOf(125_999L))
        assertEquals(CpuTime(minutes = 0L, seconds = 59L), cpuTimeOf(59_000L))
        assertEquals(CpuTime(minutes = 0L, seconds = 0L), cpuTimeOf(0L))
    }

    @Test
    fun cpu_use_is_the_cpu_time_used_over_the_time_that_passed() {
        assertEquals(25, cpuPercentBetween(1_000L, 1_500L, 2_000L))
    }

    @Test
    fun cpu_use_can_pass_100_percent_when_several_cores_work() {
        assertEquals(300, cpuPercentBetween(0L, 6_000L, 2_000L))
    }

    @Test
    fun cpu_use_is_unknown_without_two_readings_or_a_time_gap() {
        assertNull(cpuPercentBetween(null, 500L, 2_000L))
        assertNull(cpuPercentBetween(500L, null, 2_000L))
        assertNull(cpuPercentBetween(500L, 900L, 0L))
        assertNull(cpuPercentBetween(900L, 500L, 2_000L))
    }
}
