package app.tether.storage.resources

import org.junit.Assert.assertEquals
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
}
