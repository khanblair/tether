package app.tether.di

import android.content.Context
import app.tether.core.generated.LogGuard
import app.tether.core.generated.LoggingException
import app.tether.core.generated.SecretVault
import app.tether.core.generated.initLogging

/** The process log operations used by crash recording and the Data screen. */
interface LogGateway {
    fun writeLine(line: String)

    fun exportLogs(destination: String)
}

/** The core-backed logger. The core redacts secrets before writing or exporting. */
class CoreLogGateway(
    private val guard: LogGuard,
) : LogGateway {
    override fun writeLine(line: String) = guard.writeLine(line)

    override fun exportLogs(destination: String) = guard.exportLogs(destination)
}

/** Starts redacted logging once for the application process. */
fun createProcessLogGateway(
    context: Context,
    vault: SecretVault,
): LogGateway? =
    try {
        CoreLogGateway(initLogging(context.filesDir.resolve("logs").absolutePath, vault))
    } catch (_: LoggingException) {
        null
    }
