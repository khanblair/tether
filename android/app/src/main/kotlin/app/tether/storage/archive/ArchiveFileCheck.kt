package app.tether.storage.archive

import java.io.File
import java.io.InputStream
import java.security.MessageDigest

/** The read buffer for hashing: 64 KiB. Large archives are read in pieces, never in one go. */
private const val HASH_BUFFER_BYTES = 64 * 1024

/** The SHA-256 of everything [input] holds, as lower-case hex. Closes nothing: the caller does. */
fun sha256Hex(input: InputStream): String {
    val digest = MessageDigest.getInstance("SHA-256")
    val buffer = ByteArray(HASH_BUFFER_BYTES)
    while (true) {
        val read = input.read(buffer)
        if (read < 0) break
        digest.update(buffer, 0, read)
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

/** The SHA-256 of the file at [path], as lower-case hex. Throws when the file cannot be read. */
fun sha256OfFile(path: String): String = File(path).inputStream().use { sha256Hex(it) }

/** The size of the file at [path] in bytes. A missing file counts as zero bytes. */
fun fileBytes(path: String): Long = File(path).length()
