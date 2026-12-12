package app.tether.session.tools

import app.tether.session.agent.ToolCallUi

/**
 * The exit code and the elapsed time of a finished run. [exitCode] is null when the run timed
 * out or was cut, and [durationMs] is null when the result has no duration.
 */
data class RunFooter(
    val exitCode: Int?,
    val durationMs: Long?,
)

/** Chooses typed run metadata when present, then falls back to the saved output header. */
fun ToolCallUi.runFooter(): RunFooter? =
    if (exitCode != null || durationMs != null) {
        RunFooter(exitCode = exitCode, durationMs = durationMs)
    } else {
        parseRunFooter(output)
    }

/** The elapsed time split into whole minutes, whole seconds, and tenths of a second. */
data class Elapsed(
    val minutes: Long,
    val seconds: Long,
    val tenths: Long,
)

private const val EXECUTOR_PREFIX = "executor: "
private const val EXIT_CODE_PREFIX = "exit code "
private const val DURATION_PREFIX = "duration: "
private const val DURATION_SUFFIX = " ms"
private const val HEADER_LINES = 4

private const val MS_PER_SECOND = 1000L
private const val MS_PER_MINUTE = 60_000L
private const val MS_PER_TENTH = 100L

/**
 * Reads the exit code and duration from the header of a saved `run` result. The core writes the
 * header as four lines: the executor, the reason, the outcome, and the duration in milliseconds.
 * Returns null when [output] does not start with that header, such as live output that has not
 * finished, or a result that is not a run.
 */
fun parseRunFooter(output: String): RunFooter? {
    val header = output.lineSequence().take(HEADER_LINES).toList()
    if (header.firstOrNull()?.startsWith(EXECUTOR_PREFIX) != true) return null
    val exitCode =
        header
            .firstOrNull { it.startsWith(EXIT_CODE_PREFIX) }
            ?.removePrefix(EXIT_CODE_PREFIX)
            ?.toIntOrNull()
    val durationMs =
        header
            .firstOrNull { it.startsWith(DURATION_PREFIX) && it.endsWith(DURATION_SUFFIX) }
            ?.removePrefix(DURATION_PREFIX)
            ?.removeSuffix(DURATION_SUFFIX)
            ?.toLongOrNull()
    return if (exitCode == null && durationMs == null) {
        null
    } else {
        RunFooter(exitCode = exitCode, durationMs = durationMs)
    }
}

private const val REASON_PREFIX = "reason: "

/**
 * The output of a finished run without the header lines that the card already shows. The
 * executor shows as the badge, and the exit code and time show in the footer, so the header
 * would say each twice. The reason line is bookkeeping for the model. A line the card does not
 * show, such as a timeout, stays. Output with no header is returned as it is.
 */
fun stripRunHeader(output: String): String {
    val footer = parseRunFooter(output) ?: return output
    val lines = output.lines()
    val kept =
        lines.take(HEADER_LINES).filterNot { line ->
            line.startsWith(EXECUTOR_PREFIX) ||
                line.startsWith(REASON_PREFIX) ||
                (footer.exitCode != null && line == "$EXIT_CODE_PREFIX${footer.exitCode}") ||
                (footer.durationMs != null && line == "$DURATION_PREFIX${footer.durationMs} ms")
        }
    return (kept + lines.drop(HEADER_LINES)).joinToString("\n")
}

/** Splits [durationMs] into minutes, seconds, and tenths. Tenths are cut, not rounded. */
fun elapsedOf(durationMs: Long): Elapsed =
    Elapsed(
        minutes = durationMs / MS_PER_MINUTE,
        seconds = (durationMs % MS_PER_MINUTE) / MS_PER_SECOND,
        tenths = (durationMs % MS_PER_SECOND) / MS_PER_TENTH,
    )
