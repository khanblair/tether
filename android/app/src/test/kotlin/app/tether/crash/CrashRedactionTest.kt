package app.tether.crash

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class CrashRedactionTest {
    @Test
    fun a_bearer_header_value_is_masked_and_the_name_stays() {
        val out = redactCrashText("Authorization: Bearer abc123def456ghi789")

        assertEquals("Authorization: [REDACTED]", out)
    }

    @Test
    fun a_basic_header_and_a_cookie_are_masked() {
        val out = redactCrashText("Proxy-Authorization: Basic dXNlcjpwYXNz\nCookie: sid=abc")

        assertFalse(out.contains("dXNlcjpwYXNz"))
        assertFalse(out.contains("sid=abc"))
        assertTrue(out.contains("Proxy-Authorization: [REDACTED]"))
    }

    @Test
    fun key_and_password_assignments_are_masked() {
        val out = redactCrashText("failed with api_key=sk_live_1234 and password: hunter2")

        assertFalse(out.contains("sk_live_1234"))
        assertFalse(out.contains("hunter2"))
    }

    @Test
    fun a_github_token_is_masked_wherever_it_sits() {
        val token = "ghp_" + "a1B2c3D4e5F6g7H8i9J0k1L2"

        val out = redactCrashText("clone failed for $token on remote")

        assertEquals("clone failed for [REDACTED] on remote", out)
    }

    @Test
    fun an_api_secret_key_a_google_token_and_a_telegram_token_are_masked() {
        val sk = "sk-" + "abcdefghijklmnop1234"
        val google = "ya29." + "a0AfH6SMBxyz1234567890abc"
        val telegram = "123456789:" + "A".repeat(35)

        val out = redactCrashText("$sk $google $telegram")

        assertEquals("[REDACTED] [REDACTED] [REDACTED]", out)
    }

    @Test
    fun a_discord_token_is_masked() {
        val token = "M" + "a".repeat(23) + "." + "b".repeat(6) + "." + "c".repeat(27)

        assertEquals("x [REDACTED]", redactCrashText("x $token"))
    }

    @Test
    fun url_credentials_are_masked_and_the_host_stays() {
        val out = redactCrashText("fetch https://user:p4ss@example.com/repo.git failed")

        assertEquals("fetch https://[REDACTED]@example.com/repo.git failed", out)
    }

    @Test
    fun a_url_with_only_a_token_as_the_user_is_masked() {
        val out = redactCrashText("fetch https://ghp_secretvalue@example.com/a failed")

        assertEquals("fetch https://[REDACTED]@example.com/a failed", out)
    }

    @Test
    fun a_plain_url_and_ordinary_text_are_left_alone() {
        val text =
            "java.lang.IllegalStateException at 2026-12-19T10:00:00Z\nVersion: 1.2.3\n" +
                "fetch https://example.com/a?b=c failed at app.tether.Foo.bar(Foo.kt:12)"

        assertEquals(text, redactCrashText(text))
    }

    @Test
    fun the_stack_trace_in_a_report_is_scrubbed_as_well_as_the_message() {
        val token = "ghp_" + "a1B2c3D4e5F6g7H8i9J0k1L2"
        val error = IllegalStateException("Authorization: Bearer $token")

        val report = formatCrashReport(Instant.parse("2026-12-19T10:00:00Z"), "1", "main", error)

        assertFalse(report.contains(token))
        assertTrue(report.contains("Authorization: [REDACTED]"))
    }

    @Test
    fun hostile_long_lines_finish_quickly() {
        val hostile =
            listOf(
                "a.".repeat(500_000),
                "M".repeat(1_000_000),
                "sk-".repeat(300_000),
                "password ".repeat(100_000),
                " ".repeat(1_000_000),
            ).joinToString("\n")
        val started = System.nanoTime()

        redactCrashText(hostile)

        val seconds = (System.nanoTime() - started) / 1_000_000_000.0
        assertTrue("took $seconds s", seconds < LIMIT_SECONDS)
    }

    private companion object {
        const val LIMIT_SECONDS = 20.0
    }
}
