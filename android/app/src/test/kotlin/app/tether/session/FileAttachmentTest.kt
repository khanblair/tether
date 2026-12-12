package app.tether.session

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FileAttachmentTest {
    private fun read(
        name: String,
        bytes: ByteArray,
    ): FileRead = decodeTextFile(name, bytes)

    @Test
    fun a_text_file_is_read_with_its_name() {
        val result = read("notes.md", "# Notes\nline".toByteArray())

        assertEquals(FileRead.Read(TextFile("notes.md", "# Notes\nline")), result)
    }

    @Test
    fun a_file_over_the_cap_is_refused_before_it_is_decoded() {
        val result = read("big.log", ByteArray(MAX_FILE_BYTES + 1) { 'a'.code.toByte() })

        assertEquals(FileRead.Refused(FileNotice(FileRefusal.TOO_LARGE, "big.log")), result)
    }

    @Test
    fun a_file_exactly_at_the_cap_is_read() {
        val result = read("edge.txt", ByteArray(MAX_FILE_BYTES) { 'a'.code.toByte() })

        assertTrue(result is FileRead.Read)
    }

    @Test
    fun a_binary_file_is_refused_as_not_text() {
        val nul = read("data.bin", byteArrayOf(1, 2, 0, 3))
        val badUtf8 = read("photo.jpg", byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte()))

        assertEquals(FileRead.Refused(FileNotice(FileRefusal.NOT_TEXT, "data.bin")), nul)
        assertEquals(FileRead.Refused(FileNotice(FileRefusal.NOT_TEXT, "photo.jpg")), badUtf8)
    }

    @Test
    fun the_message_lists_the_typed_text_then_each_file_in_a_fence() {
        val message =
            messageWithFiles(
                "  Review this  ",
                listOf(TextFile("a.kt", "fun a() = 1\n"), TextFile("b.txt", "hello")),
            )

        assertEquals(
            "Review this\n\nFile: a.kt\n```\nfun a() = 1\n```\n\nFile: b.txt\n```\nhello\n```",
            message,
        )
    }

    @Test
    fun a_message_with_no_typed_text_is_only_the_files() {
        val message = messageWithFiles("   ", listOf(TextFile("a.txt", "x")))

        assertEquals("File: a.txt\n```\nx\n```", message)
    }

    @Test
    fun the_fence_is_longer_than_any_run_of_backticks_in_the_file() {
        assertEquals("```", fenceFor("no ticks"))
        assertEquals("```", fenceFor("a `b` c"))
        assertEquals("````", fenceFor("```kotlin\nfun a()\n```"))
        val message = messageWithFiles("", listOf(TextFile("README.md", "```\ncode\n```")))
        assertTrue(message.startsWith("File: README.md\n````\n```\ncode\n```\n````"))
    }

    @Test
    fun a_name_that_is_taken_gets_a_number_before_the_extension() {
        assertEquals("a.txt", uniqueName("a.txt", emptyList()))
        assertEquals("a (2).txt", uniqueName("a.txt", listOf("a.txt")))
        assertEquals("a (3).txt", uniqueName("a.txt", listOf("a.txt", "a (2).txt")))
        assertEquals("Makefile (2)", uniqueName("Makefile", listOf("Makefile")))
    }

    @Test
    fun a_staged_file_survives_being_saved_as_text() {
        val file = StagedFile("content://docs/1", "my notes.md")

        assertEquals(file, decodeStagedFile(file.encode()))
        assertNull(decodeStagedFile("no separator"))
    }

    @Test
    fun a_file_can_be_sent_with_no_typed_text() {
        assertTrue(composerCanSend("", false, false, false, hasFiles = true))
        assertTrue(!composerCanSend("", false, true, false, hasFiles = true))
    }
}
