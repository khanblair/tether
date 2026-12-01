package app.tether.storage.retention

import androidx.annotation.StringRes
import app.tether.R
import app.tether.storage.HISTORY_RETENTION_OPTIONS
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException

private const val FOREVER_DAYS = 0
private const val WEEK_DAYS = 7
private const val TWO_WEEKS_DAYS = 14
private const val MONTH_DAYS = 30
private const val QUARTER_DAYS = 90
private const val HALF_YEAR_DAYS = 180
private const val YEAR_DAYS = 365

/** One retention choice as the screens name it. The label is a fixed string per choice. */
enum class RetentionPeriod(
    @StringRes val labelRes: Int,
) {
    Days7(R.string.storage_retention_period_7_days),
    Days14(R.string.storage_retention_period_14_days),
    Days30(R.string.storage_retention_period_30_days),
    Days90(R.string.storage_retention_period_90_days),
    Forever(R.string.storage_retention_period_forever),
    Year1(R.string.storage_retention_period_1_year),
    Months6(R.string.storage_retention_period_6_months),
    Months3(R.string.storage_retention_period_3_months),
}

/** The Rewind data choice for [days], or null when the value is not one of the options. */
fun checkpointPeriod(days: Int): RetentionPeriod? =
    when (days) {
        WEEK_DAYS -> RetentionPeriod.Days7
        TWO_WEEKS_DAYS -> RetentionPeriod.Days14
        MONTH_DAYS -> RetentionPeriod.Days30
        QUARTER_DAYS -> RetentionPeriod.Days90
        FOREVER_DAYS -> RetentionPeriod.Forever
        else -> null
    }

/**
 * The chat history choice for [days], or null when the value is not one of the options. The same
 * day count reads differently here: 90 days is "3 months" for history, not "90 days".
 */
fun historyPeriod(days: Int): RetentionPeriod? =
    when (days) {
        FOREVER_DAYS -> RetentionPeriod.Forever
        YEAR_DAYS -> RetentionPeriod.Year1
        HALF_YEAR_DAYS -> RetentionPeriod.Months6
        QUARTER_DAYS -> RetentionPeriod.Months3
        else -> null
    }

/** The chat history choices in screen order: for ever first, then the shorter periods. */
fun historyChoicesInOrder(): List<Int> =
    HISTORY_RETENTION_OPTIONS.sortedByDescending { days ->
        if (days == FOREVER_DAYS) Int.MAX_VALUE else days
    }

/**
 * True when [candidate] keeps data for less time than [current]. Zero is for ever, which is the
 * longest choice, so any day count is shorter than for ever and for ever is never shorter.
 */
fun isShorterChoice(
    candidate: Int,
    current: Int,
): Boolean = candidate != FOREVER_DAYS && (current == FOREVER_DAYS || candidate < current)

/**
 * The reason a storage call failed. Any error that is not a storage failure is
 * [StorageFailure.Other].
 */
fun storageFailureOf(error: Throwable): StorageFailure =
    (error as? StorageFailureException)?.failure ?: StorageFailure.Other
