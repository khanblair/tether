package app.tether.storage.archive

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.security.MessageDigest

class ArchiveFileCheckTest {
    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun the_hash_of_empty_input_is_the_known_sha256() {
        assertEquals(
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            sha256Hex("".byteInputStream()),
        )
    }

    @Test
    fun the_hash_of_abc_is_the_known_sha256() {
        assertEquals(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            sha256Hex("abc".byteInputStream()),
        )
    }

    @Test
    fun input_longer_than_one_read_buffer_hashes_the_same_as_one_digest() {
        val bytes = ByteArray(200_000) { (it % 251).toByte() }
        val expected =
            MessageDigest
                .getInstance(
                    "SHA-256",
                ).digest(bytes)
                .joinToString("") { "%02x".format(it) }
        assertEquals(expected, sha256Hex(bytes.inputStream()))
    }

    @Test
    fun a_file_is_hashed_and_measured_by_its_path() {
        val file: File = folder.newFile("saved.zip").apply { writeText("abc") }
        assertEquals(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            sha256OfFile(file.absolutePath),
        )
        assertEquals(3L, fileBytes(file.absolutePath))
    }

    @Test
    fun a_missing_file_counts_as_zero_bytes() {
        assertEquals(0L, fileBytes(folder.root.resolve("missing.zip").absolutePath))
    }
}
