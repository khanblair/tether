package app.tether.storage.machine

import android.text.format.Formatter
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.storage.StorageFailure

/** A size in bytes as text, such as "12 MB". */
@Composable
internal fun formatSize(bytes: Long): String =
    Formatter.formatShortFileSize(LocalContext.current, bytes)

/** The words of one confirmation sheet on the storage machine screens. */
internal class MachineConfirmTexts(
    val title: String,
    val body: String,
    val details: List<String>,
    val confirm: String,
)

/** The text for a failed removal. Only a busy project has its own words. Null when none failed. */
@Composable
internal fun machineFailureText(failure: StorageFailure?): String? =
    when (failure) {
        null -> null
        StorageFailure.Busy -> stringResource(R.string.storage_machine_busy)
        else -> stringResource(R.string.storage_machine_failed)
    }
