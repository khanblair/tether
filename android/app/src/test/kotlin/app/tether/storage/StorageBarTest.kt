package app.tether.storage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class StorageBarTest {
    private fun row(
        category: StorageCategory,
        bytes: Long,
    ) = StorageRow(category, bytes, StorageBadge.YourData)

    @Test
    fun zero_rows_are_dropped() {
        val segments = barSegments(listOf(row(StorageCategory.Projects, 0L)))

        assertTrue(segments.isEmpty())
    }

    @Test
    fun the_parts_are_ordered_largest_first() {
        val segments =
            barSegments(
                listOf(
                    row(StorageCategory.Sessions, 300L),
                    row(StorageCategory.Projects, 700L),
                ),
            )

        assertEquals(
            listOf(StorageCategory.Projects, StorageCategory.Sessions),
            segments.map { it.category },
        )
    }

    @Test
    fun parts_under_two_percent_merge_into_one_other_part_last() {
        val segments =
            barSegments(
                listOf(
                    row(StorageCategory.Projects, 1_000L),
                    row(StorageCategory.Sessions, 500L),
                    row(StorageCategory.Keys, 19L),
                    row(StorageCategory.Caches, 1L),
                ),
            )

        assertEquals(
            listOf(
                BarSegment(StorageCategory.Projects, 1_000L),
                BarSegment(StorageCategory.Sessions, 500L),
                BarSegment(null, 20L),
            ),
            segments,
        )
    }

    @Test
    fun a_part_of_exactly_two_percent_is_not_merged() {
        val segments =
            barSegments(
                listOf(
                    row(StorageCategory.Projects, 98L),
                    row(StorageCategory.Sessions, 2L),
                ),
            )

        assertEquals(2, segments.size)
        assertEquals(StorageCategory.Sessions, segments.last().category)
    }

    @Test
    fun an_all_zero_total_gives_no_parts() {
        val segments =
            barSegments(
                listOf(
                    row(StorageCategory.Projects, 0L),
                    row(StorageCategory.Keys, 0L),
                ),
            )

        assertTrue(segments.isEmpty())
    }
}
