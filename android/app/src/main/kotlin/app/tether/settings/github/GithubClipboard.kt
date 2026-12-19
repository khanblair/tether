package app.tether.settings.github

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.PersistableBundle

/**
 * Puts [text] on the clipboard under a plain label. Does nothing when no clipboard is there. With
 * [sensitive], Android 13 and later hide the copied text from the clipboard preview and other
 * apps' suggestions. Earlier versions have no such flag.
 */
internal fun copyToClipboard(
    context: Context,
    text: String,
    sensitive: Boolean = false,
) {
    val manager = context.getSystemService(ClipboardManager::class.java) ?: return
    val clip = ClipData.newPlainText("", text)
    if (sensitive && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        clip.description.extras =
            PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }
    }
    manager.setPrimaryClip(clip)
}

/** The first text item on the clipboard, trimmed, or null when there is none. */
internal fun readClipboardText(context: Context): String? {
    val manager = context.getSystemService(ClipboardManager::class.java)
    val item = manager?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)
    return item
        ?.coerceToText(context)
        ?.toString()
        ?.trim()
        ?.takeIf { it.isNotEmpty() }
}
