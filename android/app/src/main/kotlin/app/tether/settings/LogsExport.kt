package app.tether.settings

import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.di.LogGateway
import app.tether.messages.AppMessages
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.OutputStream

private const val LOG_MIME_TYPE = "text/plain"
private const val LOG_FILE_NAME = "tether-logs.txt"

/** Exports the redacted core log through a cache file and the selected document stream. */
internal fun exportLogsTo(
    source: LogGateway,
    cacheFile: File,
    target: OutputStream?,
): Boolean {
    if (target == null) return false
    return try {
        target.use { output ->
            source.exportLogs(cacheFile.absolutePath)
            cacheFile.inputStream().use { input -> input.copyTo(output) }
        }
        true
    } catch (_: Exception) {
        false
    } finally {
        cacheFile.delete()
    }
}

/** A Data screen row for saving the process log. A null URI means the picker was cancelled. */
@Composable
internal fun LogsExportSection(
    source: LogGateway?,
    messages: AppMessages,
) {
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    val done = stringResource(R.string.logs_export_done)
    val failed = stringResource(R.string.logs_export_failed)
    val picker =
        rememberLauncherForActivityResult(
            ActivityResultContracts.CreateDocument(LOG_MIME_TYPE),
        ) { uri ->
            if (uri != null && source != null) {
                scope.launch {
                    val saved = exportSelectedLogs(context, source, uri)
                    messages.show(if (saved) done else failed)
                }
            }
        }
    SectionTitle(text = stringResource(R.string.logs_section_title))
    ListGroup {
        ListRow(
            title = stringResource(R.string.logs_export_title),
            subtitle = stringResource(R.string.logs_export_note),
            enabled = source != null,
            onClick =
                if (source == null) {
                    null
                } else {
                    { picker.launch(LOG_FILE_NAME) }
                },
        )
    }
}

private suspend fun exportSelectedLogs(
    context: Context,
    source: LogGateway,
    uri: Uri,
): Boolean =
    withContext(Dispatchers.IO) {
        runCatching {
            val cache = File.createTempFile("tether-logs-", ".txt", context.cacheDir)
            try {
                val target =
                    runCatching { context.contentResolver.openOutputStream(uri, "w") }
                        .getOrNull()
                exportLogsTo(source, cache, target)
            } finally {
                cache.delete()
            }
        }.getOrDefault(false)
    }
