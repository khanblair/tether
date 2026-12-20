package app.tether.settings.mcp

import org.junit.Assert.assertEquals
import org.junit.Test

class McpStatusTest {
    @Test
    fun the_core_word_needs_sign_in_maps_to_needs_sign_in() {
        assertEquals(McpStatus.NeedsSignIn, McpStatus.fromCore("needs_sign_in"))
    }

    @Test
    fun an_unknown_status_word_counts_as_not_tried() {
        assertEquals(McpStatus.NotTried, McpStatus.fromCore("something_new"))
    }
}
