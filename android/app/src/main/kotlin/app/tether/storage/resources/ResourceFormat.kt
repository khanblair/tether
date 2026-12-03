package app.tether.storage.resources

import java.util.Locale

private const val KIB = 1024L
private const val MIB = KIB * 1024L
private const val GIB = MIB * 1024L
private const val SECONDS_PER_MINUTE = 60L
private const val MS_PER_SECOND = 1000L

/** The unit a byte count is shown in. The screen maps each unit to its text. */
enum class ByteUnit {
    Bytes,
    Kilobytes,
    Megabytes,
    Gigabytes,
}

/** A byte count as a number text and its unit, for example "12.5" and [ByteUnit.Megabytes]. */
data class ByteCount(
    val value: String,
    val unit: ByteUnit,
)

/** A CPU time split into whole minutes and seconds. */
data class CpuTime(
    val minutes: Long,
    val seconds: Long,
)

/** Picks the unit for [bytes] and rounds it: whole bytes, one decimal for larger units. */
fun formatByteCount(bytes: Long): ByteCount =
    when {
        bytes >= GIB -> ByteCount(oneDecimal(bytes, GIB), ByteUnit.Gigabytes)
        bytes >= MIB -> ByteCount(oneDecimal(bytes, MIB), ByteUnit.Megabytes)
        bytes >= KIB -> ByteCount(oneDecimal(bytes, KIB), ByteUnit.Kilobytes)
        else -> ByteCount(bytes.toString(), ByteUnit.Bytes)
    }

/** Splits a CPU time in milliseconds into whole minutes and seconds, rounding down. */
fun cpuTimeOf(milliseconds: Long): CpuTime {
    val totalSeconds = milliseconds / MS_PER_SECOND
    return CpuTime(
        minutes = totalSeconds / SECONDS_PER_MINUTE,
        seconds = totalSeconds % SECONDS_PER_MINUTE,
    )
}

private fun oneDecimal(
    bytes: Long,
    unit: Long,
): String = String.format(Locale.ROOT, "%.1f", bytes.toDouble() / unit.toDouble())
