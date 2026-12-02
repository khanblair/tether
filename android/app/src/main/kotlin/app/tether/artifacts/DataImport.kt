package app.tether.artifacts

import android.content.Context
import android.net.Uri
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.Reader

/**
 * Opens the system file picker and parses the chosen file off the main thread. [importKind]
 * is read when the file arrives: "json" or, for anything else, CSV.
 */
@Composable
internal fun rememberDataImportPicker(
    importKind: () -> String,
    onImported: (DataContent) -> Unit,
    onFailed: () -> Unit,
): ManagedActivityResultLauncher<Array<String>, Uri?> {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    return rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            scope.launch {
                withContext(Dispatchers.IO) {
                    runCatching { readImport(context, uri, importKind()) }
                }.onSuccess(onImported)
                    .onFailure { onFailed() }
            }
        }
    }
}

private fun readImport(
    context: Context,
    uri: Uri,
    kind: String,
): DataContent {
    val text =
        context.contentResolver.openInputStream(uri)?.use { stream ->
            stream.bufferedReader().use(::readBounded)
        } ?: error("Import unavailable")
    return if (kind == "json") parseJsonData(text) else parseCsvData(text)
}

private fun readBounded(reader: Reader): String {
    val text = StringBuilder()
    val buffer = CharArray(READ_BUFFER_CHARS)
    while (true) {
        val count = reader.read(buffer)
        if (count < 0) return text.toString()
        require(text.length + count <= MAX_IMPORT_CHARS)
        text.append(buffer, 0, count)
    }
}

private const val READ_BUFFER_CHARS = 8192
