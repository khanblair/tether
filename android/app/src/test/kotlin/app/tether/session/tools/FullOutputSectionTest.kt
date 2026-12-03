package app.tether.session.tools

import org.junit.Assert.assertEquals
import org.junit.Test

class FullOutputSectionTest {
    @Test
    fun an_elided_output_with_a_loader_returns_its_blob_id() {
        val output = "preview\n[812 bytes elided, full output stored: blob-7]"

        assertEquals("blob-7", loadableFullOutputBlobId(output) {})
    }

    @Test
    fun an_elided_output_without_a_loader_has_no_load_control() {
        val output = "preview\n[812 bytes elided, full output stored: blob-7]"

        assertEquals(null, loadableFullOutputBlobId(output, null))
    }

    @Test
    fun output_without_an_elided_marker_has_no_load_control() {
        assertEquals(null, loadableFullOutputBlobId("preview", {}))
    }
}
