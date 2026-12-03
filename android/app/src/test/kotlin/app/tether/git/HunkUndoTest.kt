package app.tether.git

import app.tether.core.generated.HunkInput
import app.tether.core.generated.HunkLineInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class HunkUndoTest {
    @Test
    fun context_added_and_removed_lines_map_to_their_core_lines() {
        assertEquals(
            HunkLineInput.Context("same"),
            line(DiffLineKind.Context, "same").toHunkLineInput(),
        )
        assertEquals(HunkLineInput.Added("new"), line(DiffLineKind.Added, "new").toHunkLineInput())
        assertEquals(
            HunkLineInput.Removed("old"),
            line(DiffLineKind.Removed, "old").toHunkLineInput(),
        )
    }

    @Test
    fun the_no_newline_marker_has_no_core_line() {
        assertNull(line(DiffLineKind.Note, "").toHunkLineInput())
    }

    @Test
    fun a_hunk_header_gives_its_four_numbers_and_a_missing_count_is_one() {
        val hunk = DiffHunk("@@ -3,2 +5 @@ fun run()", emptyList())

        assertEquals(
            HunkInput(
                oldStart = 3u,
                oldLen = 2u,
                newStart = 5u,
                newLen = 1u,
                lines = emptyList(),
            ),
            hunk.toHunkInput(),
        )
    }

    @Test
    fun a_hunk_maps_its_lines_in_order_and_drops_the_marker() {
        val hunk =
            DiffHunk(
                header = "@@ -1 +1 @@",
                lines =
                    listOf(
                        line(DiffLineKind.Removed, "old"),
                        line(DiffLineKind.Added, "new"),
                        line(DiffLineKind.Note, ""),
                    ),
            )

        assertEquals(
            HunkInput(
                oldStart = 1u,
                oldLen = 1u,
                newStart = 1u,
                newLen = 1u,
                lines = listOf(HunkLineInput.Removed("old"), HunkLineInput.Added("new")),
            ),
            hunk.toHunkInput(),
        )
    }

    @Test
    fun a_header_that_is_not_a_hunk_gives_no_input() {
        assertNull(DiffHunk("not a header", emptyList()).toHunkInput())
    }

    private fun line(
        kind: DiffLineKind,
        text: String,
    ) = DiffLineModel(kind = kind, oldNo = null, newNo = null, text = text)
}
