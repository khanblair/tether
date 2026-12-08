package app.tether.greeting

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate

class GreetingSourceTest {
    private var date = LocalDate.of(2026, 12, 8)
    private var draws = 0L

    private fun source(name: String = "") =
        GreetingSource(profileName = { name }, today = { date }, newSeed = { ++draws })

    @Test
    fun the_seed_holds_still_while_the_date_is_the_same() {
        val source = source()

        assertEquals(source.seed(), source.seed())
        assertEquals(1L, draws)
    }

    @Test
    fun a_new_date_draws_a_new_seed() {
        val source = source()
        val first = source.seed()

        date = date.plusDays(1)

        assertNotEquals(first, source.seed())
        assertEquals(2L, draws)
    }

    @Test
    fun the_name_is_trimmed_and_read_fresh() {
        var stored = "  Blair "
        val source = GreetingSource(profileName = { stored })

        assertEquals("Blair", source.name())
        stored = ""
        assertEquals("", source.name())
    }
}

class PickGreetingTest {
    private val plain = listOf("plain one", "plain two", "plain three")
    private val named = listOf("Hello, %1\$s.", "%1\$s, take your time.")

    @Test
    fun the_same_seed_gives_the_same_line() {
        assertEquals(
            pickGreeting(plain, named, "Ada", seed = 42L),
            pickGreeting(plain, named, "Ada", seed = 42L),
        )
    }

    @Test
    fun without_a_name_only_plain_lines_are_used() {
        val picks = (0L..200L).map { pickGreeting(plain, named, "", it) }

        assertTrue(picks.all { it in plain })
        assertTrue(picks.toSet().size == plain.size)
    }

    @Test
    fun a_blank_name_counts_as_no_name() {
        val picks = (0L..200L).map { pickGreeting(plain, named, "   ", it) }

        assertTrue(picks.all { it in plain })
    }

    @Test
    fun with_a_name_about_half_the_lines_carry_it() {
        val picks = (0L..999L).map { pickGreeting(plain, named, "Ada", it) }
        val withName = picks.count { "Ada" in it }

        assertTrue("named picks: $withName", withName in 400..600)
        assertTrue(picks.none { "%1\$s" in it })
    }

    @Test
    fun a_missing_named_list_falls_back_to_plain() {
        val picks = (0L..50L).map { pickGreeting(plain, emptyList(), "Ada", it) }

        assertTrue(picks.all { it in plain })
        assertFalse(picks.isEmpty())
    }
}

class SuggestionTest {
    @Test
    fun the_next_suggestion_has_its_text_and_a_new_version() {
        val first = Suggestion("").next("Explain a hash map")
        val second = first.next("Explain a hash map")

        assertEquals("Explain a hash map", first.text)
        assertEquals(1, first.version)
        assertEquals(2, second.version)
    }
}
