package app.tether.session.context

/** The sum of the approximate tokens of every part. */
val ContextReport.partsTotal: Long
    get() = parts.sumOf { it.approxTokens }

/**
 * The length of one part's bar, from 0 to 1. Bars share the window when it is known, so they add
 * up to the percent used. Without a window they share [total], the sum of the parts.
 */
fun partFraction(
    tokens: Long,
    window: Long?,
    total: Long,
): Float {
    val scale = window?.coerceAtLeast(1L) ?: total
    if (scale <= 0L) return 0f
    val ratio = tokens.coerceAtLeast(0L).toDouble() / scale.toDouble()
    return ratio.coerceIn(0.0, 1.0).toFloat()
}
