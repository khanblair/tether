package app.tether.settings.quality

/** The result of reading a typed limit. */
sealed interface LimitParse {
    /** A limit the core accepts. */
    data class Valid(
        val value: Int,
    ) : LimitParse

    /** A limit the core would refuse, with the reason. */
    data class Invalid(
        val error: QualityInputError,
    ) : LimitParse
}

/**
 * Reads a typed limit. Only digits count, with no sign and no decimal point. The core accepts
 * 1 to 10000, so the same range is checked here before the core is called.
 */
fun parseQualityLimit(text: String): LimitParse {
    val trimmed = text.trim()
    val value = trimmed.toIntOrNull()
    return when {
        trimmed.isEmpty() -> LimitParse.Invalid(QualityInputError.Empty)
        !trimmed.all { it in '0'..'9' } -> LimitParse.Invalid(QualityInputError.NotWhole)
        value != null && value in QualityCatalog.MIN_LIMIT..QualityCatalog.MAX_LIMIT ->
            LimitParse.Valid(value)
        else -> LimitParse.Invalid(QualityInputError.OutOfRange)
    }
}
