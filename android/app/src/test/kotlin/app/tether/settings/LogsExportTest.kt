package app.tether.settings

import app.tether.di.LogGateway
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File

class LogsExportTest {
    @Test
    fun export_copies_core_output_and_removes_cache_file() {
        val source = FakeLogGateway("redacted line")
        val cache = File.createTempFile("tether-log-test-", ".txt")
        val target = ByteArrayOutputStream()

        assertTrue(exportLogsTo(source, cache, target))
        assertEquals("redacted line", target.toString(Charsets.UTF_8.name()))
        assertFalse(cache.exists())
    }

    @Test
    fun export_failure_removes_cache_file_and_returns_false() {
        val source = FakeLogGateway("unused", fail = true)
        val cache = File.createTempFile("tether-log-test-", ".txt")

        assertFalse(exportLogsTo(source, cache, ByteArrayOutputStream()))
        assertFalse(cache.exists())
    }

    @Test
    fun cancelled_picker_does_not_call_core_or_leave_cache_file() {
        val source = FakeLogGateway("unused")
        val cache = File.createTempFile("tether-log-test-", ".txt")

        assertFalse(exportLogsTo(source, cache, null))
        assertEquals(0, source.exports)
        assertTrue(cache.exists())
        cache.delete()
    }

    private class FakeLogGateway(
        private val content: String,
        private val fail: Boolean = false,
    ) : LogGateway {
        var exports = 0

        override fun writeLine(line: String) = Unit

        override fun exportLogs(destination: String) {
            exports += 1
            if (fail) error("export failed")
            File(destination).writeText(content)
        }
    }
}
