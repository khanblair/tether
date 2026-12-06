package app.tether.settings.connectors

import app.tether.core.generated.GoogleRuntimeException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreGoogleGatewayMappingTest {
    @Test
    fun a_cancel_becomes_the_cancel_type() {
        assertTrue(GoogleRuntimeException.Cancelled().toCallError() is GoogleCancelled)
    }

    @Test
    fun a_denied_expired_or_offline_sign_in_keeps_its_reason() {
        assertEquals(GoogleFailure.Denied, GoogleRuntimeException.SignInDenied().failure())
        assertEquals(GoogleFailure.Expired, GoogleRuntimeException.SignInExpired().failure())
        assertEquals(GoogleFailure.Offline, GoogleRuntimeException.NoNetwork().failure())
    }

    @Test
    fun every_other_error_is_unknown() {
        listOf(
            GoogleRuntimeException.NotAvailable(),
            GoogleRuntimeException.NotSignedIn(),
            GoogleRuntimeException.RateLimited(),
            GoogleRuntimeException.Other(),
        ).forEach { error ->
            assertEquals(error.toString(), GoogleFailure.Unknown, error.failure())
        }
    }

    private fun GoogleRuntimeException.failure(): GoogleFailure =
        (toCallError() as GoogleCallFailed).failure
}
