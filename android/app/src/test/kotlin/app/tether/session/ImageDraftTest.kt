package app.tether.session

import app.tether.R
import app.tether.core.generated.SessionRuntimeException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ImageDraftTest {
    @Test fun supportedImageTypesEnterTheTray() {
        assertTrue(isImageType("image/png"))
        assertTrue(isImageType("image/jpeg"))
        assertTrue(isImageType("image/webp"))
        assertTrue(isImageType("image/gif"))
    }

    @Test fun arbitraryContentCannotEnterTheTray() {
        assertFalse(isImageType("text/plain"))
        assertFalse(isImageType("image/svg+xml"))
    }

    @Test fun coreImageFailuresMapToSpecificComposerReasons() {
        assertEquals(
            R.string.composer_image_too_large,
            imageSendFailureRes(SessionRuntimeException.ImageTooLarge(1uL)),
        )
        assertEquals(
            R.string.composer_image_type_not_allowed,
            imageSendFailureRes(SessionRuntimeException.UnsupportedImageType()),
        )
    }
}
