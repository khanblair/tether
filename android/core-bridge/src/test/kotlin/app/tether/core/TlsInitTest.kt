package app.tether.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class TlsInitTest {
    @Test
    fun success_returns_true_and_passes_the_application_context_once() {
        val applicationContext = Any()
        var receivedContext: Any? = null
        var nativeCalls = 0

        val result =
            TlsInit.init(
                loader = NativeLoader {},
                context = applicationContext,
                nativeCall =
                    NativeInitCall { context ->
                        nativeCalls += 1
                        receivedContext = context
                        true
                    },
            )

        assertTrue(result)
        assertEquals(1, nativeCalls)
        assertSame(applicationContext, receivedContext)
    }

    @Test
    fun a_missing_library_returns_false_and_reports_the_error() {
        val error = UnsatisfiedLinkError("missing library")
        val failures = mutableListOf<Throwable?>()

        val result =
            TlsInit.init(
                loader = NativeLoader { throw error },
                context = Any(),
                nativeCall = NativeInitCall { true },
                onFailure = { failures += it },
            )

        assertFalse(result)
        assertSame(error, failures.single())
    }

    @Test
    fun a_failed_native_init_returns_false_and_reports_the_error() {
        val error = IllegalStateException("verifier unavailable")
        val failures = mutableListOf<Throwable?>()

        val result =
            TlsInit.init(
                loader = NativeLoader {},
                context = Any(),
                nativeCall = NativeInitCall { throw error },
                onFailure = { failures += it },
            )

        assertFalse(result)
        assertSame(error, failures.single())
    }

    @Test
    fun a_security_failure_returns_false_and_reports_the_error() {
        val error = SecurityException("native access denied")
        val failures = mutableListOf<Throwable?>()

        val result =
            TlsInit.init(
                loader = NativeLoader { throw error },
                context = Any(),
                nativeCall = NativeInitCall { true },
                onFailure = { failures += it },
            )

        assertFalse(result)
        assertSame(error, failures.single())
    }

    @Test
    fun a_false_native_result_returns_false_and_reports_failure() {
        val failures = mutableListOf<Throwable?>()

        val result =
            TlsInit.init(
                loader = NativeLoader {},
                context = Any(),
                nativeCall = NativeInitCall { false },
                onFailure = { failures += it },
            )

        assertFalse(result)
        assertEquals(1, failures.size)
        assertNull(failures.single())
    }

    @Test
    fun calling_init_twice_calls_native_init_twice() {
        var nativeCalls = 0
        val nativeCall =
            NativeInitCall<Any> {
                nativeCalls += 1
                true
            }

        val first = TlsInit.init(NativeLoader {}, Any(), nativeCall)
        val second = TlsInit.init(NativeLoader {}, Any(), nativeCall)

        assertTrue(first)
        assertTrue(second)
        assertEquals(2, nativeCalls)
    }
}
