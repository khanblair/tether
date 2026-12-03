package app.tether.storage.resources

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R

/** A byte count as text with its unit, for example "12.5 MB". */
@Composable
internal fun byteLabel(bytes: Long): String {
    val count = formatByteCount(bytes)
    return when (count.unit) {
        ByteUnit.Bytes -> stringResource(R.string.resource_size_bytes, count.value)
        ByteUnit.Kilobytes -> stringResource(R.string.resource_size_kilobytes, count.value)
        ByteUnit.Megabytes -> stringResource(R.string.resource_size_megabytes, count.value)
        ByteUnit.Gigabytes -> stringResource(R.string.resource_size_gigabytes, count.value)
    }
}
