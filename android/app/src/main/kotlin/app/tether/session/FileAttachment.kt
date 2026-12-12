package app.tether.session

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.net.toUri
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction

/** At most this many files go with one message. */
internal const val MAX_FILES = 3

/** A file over this size is refused. About 25,000 tokens of text, so a small model can read it. */
internal const val MAX_FILE_BYTES = 100 * 1024

private const val READ_BUFFER_BYTES = 8 * 1024
private const val MIN_FENCE_LENGTH = 3

/** A text file read for a message: its display name and its content. */
internal data class TextFile(
    val name: String,
    val text: String,
)

/** Why a picked file is not attached. The composer shows one line for each reason. */
internal enum class FileRefusal { TOO_LARGE, NOT_TEXT, UNREADABLE, TOO_MANY }

/** A refusal and the name of the file it is about. [name] is blank for [FileRefusal.TOO_MANY]. */
internal data class FileNotice(
    val refusal: FileRefusal,
    val name: String = "",
)

/** The result of reading one file: its text, or the reason it cannot go with the message. */
internal sealed interface FileRead {
    data class Read(
        val file: TextFile,
    ) : FileRead

    data class Refused(
        val notice: FileNotice,
    ) : FileRead
}

/**
 * Reads [bytes] as the text of a file called [name]. A file over [MAX_FILE_BYTES], one that is not
 * valid UTF-8, and one with a NUL character (a binary file) are refused, so the model never gets
 * bytes it cannot read.
 */
internal fun decodeTextFile(
    name: String,
    bytes: ByteArray,
): FileRead {
    val tooLarge = bytes.size > MAX_FILE_BYTES
    val text = if (tooLarge) null else strictUtf8(bytes)
    return when {
        tooLarge -> FileRead.Refused(FileNotice(FileRefusal.TOO_LARGE, name))
        text == null || '\u0000' in text -> FileRead.Refused(FileNotice(FileRefusal.NOT_TEXT, name))
        else -> FileRead.Read(TextFile(name, text))
    }
}

private fun strictUtf8(bytes: ByteArray): String? =
    try {
        Charsets.UTF_8
            .newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes))
            .toString()
    } catch (_: CharacterCodingException) {
        null
    }

/**
 * The message the model gets: the typed text, then each file as a fenced block that starts with
 * its name. The fence is longer than any run of backticks in the file, so the file cannot end the
 * block early.
 */
internal fun messageWithFiles(
    message: String,
    files: List<TextFile>,
): String =
    (listOf(message.trim()).filter(String::isNotEmpty) + files.map(::fileBlock))
        .joinToString(separator = "\n\n")

private fun fileBlock(file: TextFile): String {
    val fence = fenceFor(file.text)
    val name = file.name.replace('\n', ' ')
    return "File: $name\n$fence\n${file.text.trimEnd('\n')}\n$fence"
}

/** A backtick fence of at least three, one longer than the longest run of backticks in [text]. */
internal fun fenceFor(text: String): String {
    val longest = Regex("`+").findAll(text).maxOfOrNull { it.value.length } ?: 0
    return "`".repeat(maxOf(MIN_FENCE_LENGTH, longest + 1))
}

/** [name], or [name] with " (2)", " (3)" and so on before the extension, so no two chips match. */
internal fun uniqueName(
    name: String,
    taken: Collection<String>,
): String {
    if (name !in taken) return name
    val dot = name.lastIndexOf('.').takeIf { it > 0 } ?: name.length
    return generateSequence(2) { it + 1 }
        .map { "${name.substring(0, dot)} ($it)${name.substring(dot)}" }
        .first { it !in taken }
}

/** A picked file waiting for Send. It is kept as two strings so the composer can save it. */
internal data class StagedFile(
    val uri: String,
    val name: String,
)

internal fun StagedFile.encode(): String = "$uri\n${name.replace('\n', ' ')}"

internal fun decodeStagedFile(value: String): StagedFile? =
    value.indexOf('\n').takeIf { it > 0 }?.let { StagedFile(value.take(it), value.drop(it + 1)) }

/** The files staged after a pick, and the first refusal to tell the person about. */
internal data class FilePick(
    val staged: List<StagedFile>,
    val notice: FileNotice?,
)

/**
 * Reads each of [uris] and stages the ones that are text, up to [MAX_FILES] in all. Call this only
 * from a background dispatcher.
 */
internal fun Context.stagePicked(
    uris: List<Uri>,
    current: List<StagedFile>,
): FilePick {
    var staged = current
    var notice: FileNotice? = null
    for (uri in uris) {
        if (staged.size >= MAX_FILES) {
            notice = notice ?: FileNotice(FileRefusal.TOO_MANY)
            break
        }
        val name = displayName(uri)
        when (val read = readTextFile(uri, name)) {
            is FileRead.Read -> {
                keepAccess(uri)
                val unique = uniqueName(name, staged.map { it.name })
                staged = staged + StagedFile(uri.toString(), unique)
            }
            is FileRead.Refused -> notice = notice ?: read.notice
        }
    }
    return FilePick(staged, notice)
}

/**
 * The text of every staged file, or the first refusal. Call this only from a background
 * dispatcher.
 */
internal fun Context.readStaged(staged: List<StagedFile>): Pair<List<TextFile>, FileNotice?> {
    val reads = staged.map { readTextFile(it.uri.toUri(), it.name) }
    val files = reads.filterIsInstance<FileRead.Read>().map { it.file }
    val refused = reads.filterIsInstance<FileRead.Refused>().firstOrNull()?.notice
    return files to refused
}

internal fun Context.readTextFile(
    uri: Uri,
    name: String,
): FileRead =
    try {
        val bytes = contentResolver.openInputStream(uri)?.use { it.readUpTo(MAX_FILE_BYTES + 1) }
        if (bytes == null) unreadable(name) else decodeTextFile(name, bytes)
    } catch (_: IOException) {
        unreadable(name)
    } catch (_: SecurityException) {
        unreadable(name)
    }

private fun unreadable(name: String): FileRead =
    FileRead.Refused(FileNotice(FileRefusal.UNREADABLE, name))

/** Reads at most [limit] bytes, so a huge file is never held in memory. */
private fun InputStream.readUpTo(limit: Int): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(READ_BUFFER_BYTES)
    while (out.size() < limit) {
        val count = read(buffer, 0, minOf(buffer.size, limit - out.size()))
        if (count < 0) break
        out.write(buffer, 0, count)
    }
    return out.toByteArray()
}

private fun Context.displayName(uri: Uri): String =
    contentResolver
        .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        ?.takeIf(String::isNotBlank)
        ?: uri.lastPathSegment
            .orEmpty()
            .substringAfterLast('/')
            .ifBlank { "file" }

/** Asks Android to keep read access after a restart. Some providers refuse; that is fine. */
private fun Context.keepAccess(uri: Uri) {
    runCatching {
        contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
}
