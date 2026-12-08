package app.tether.greeting

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Checks the greeting text itself: how many lines there are, and the rules the lines follow. */
class GreetingStringsTest {
    private val arrays: Map<String, List<String>> by lazy { readArrays() }

    private fun readArrays(): Map<String, List<String>> {
        val file = File("src/main/res/values/strings_greetings.xml")
        val document = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
        val nodes = document.getElementsByTagName("string-array")
        return (0 until nodes.length).associate { index ->
            val node = nodes.item(index)
            val items = (node as org.w3c.dom.Element).getElementsByTagName("item")
            node.attributes.getNamedItem("name").nodeValue to
                (0 until items.length).map { items.item(it).textContent }
        }
    }

    private val kinds = listOf("chat", "project", "artifacts")

    @Test
    fun every_kind_has_plain_named_and_suggestion_lists() {
        kinds.forEach { kind ->
            assertTrue("greetings_$kind", arrays.containsKey("greetings_$kind"))
            assertTrue("greetings_${kind}_named", arrays.containsKey("greetings_${kind}_named"))
            assertTrue("suggestions_$kind", arrays.containsKey("suggestions_$kind"))
        }
    }

    @Test
    fun there_are_at_least_eighty_greeting_lines() {
        val total =
            kinds.sumOf {
                arrays.getValue("greetings_$it").size +
                    arrays.getValue("greetings_${it}_named").size
            }

        assertTrue("greeting lines: $total", total >= 80)
    }

    @Test
    fun plain_lines_have_no_placeholder_and_named_lines_have_exactly_one() {
        kinds.forEach { kind ->
            arrays.getValue("greetings_$kind").forEach { assertEquals(it, 0, placeholders(it)) }
            arrays
                .getValue(
                    "greetings_${kind}_named",
                ).forEach { assertEquals(it, 1, placeholders(it)) }
        }
    }

    @Test
    fun each_kind_has_three_or_four_suggestions() {
        kinds.forEach { kind ->
            val count = arrays.getValue("suggestions_$kind").size
            assertTrue("suggestions_$kind: $count", count in 3..4)
        }
    }

    @Test
    fun no_line_has_an_em_dash_an_emoji_or_a_time_of_day_word() {
        val timeWords =
            Regex("\\b(morning|afternoon|evening|night|tonight|today)\\b", RegexOption.IGNORE_CASE)
        arrays.values.flatten().forEach { line ->
            assertTrue(line, '—' !in line && '–' !in line)
            assertTrue(line, line.none { it.code > 0x2FFF })
            assertTrue(line, !timeWords.containsMatchIn(line))
        }
    }

    @Test
    fun no_line_repeats_inside_its_list() {
        arrays.forEach { (name, lines) -> assertEquals(name, lines.size, lines.toSet().size) }
    }

    private fun placeholders(line: String) = Regex("%1\\\$s").findAll(line).count()
}
