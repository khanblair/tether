package app.tether.greeting

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Checks the greeting text itself: how many lines there are, and the rules the lines follow. */
class GreetingStringsTest {
    private val arrays: Map<String, List<String>> by lazy {
        listOf("strings_greetings.xml", "strings_greetings_lists.xml")
            .map { readArrays(File("src/main/res/values/$it")) }
            .fold(emptyMap()) { all, next -> all + next }
    }

    private fun readArrays(file: File): Map<String, List<String>> {
        val document = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
        val nodes = document.getElementsByTagName("string-array")
        return (0 until nodes.length).associate { index ->
            val node = nodes.item(index) as Element
            val items = node.getElementsByTagName("item")
            node.getAttribute("name") to (0 until items.length).map { items.item(it).textContent }
        }
    }

    private val startKinds = listOf("chat", "project", "artifacts")
    private val listKinds =
        listOf("sessions", "projects", "tasks", "knowledge", "tools", "runs", "usage")

    private fun greetingArrays(): List<List<String>> =
        startKinds.flatMap {
            listOf(arrays.getValue("greetings_$it"), arrays.getValue("greetings_${it}_named"))
        } +
            listKinds.flatMap {
                listOf(
                    arrays.getValue("greetings_list_$it"),
                    arrays.getValue("greetings_list_${it}_named"),
                )
            }

    @Test
    fun the_test_knows_every_kind() {
        assertEquals(startKinds.size + listKinds.size, GreetingKind.entries.size)
    }

    @Test
    fun every_kind_has_a_plain_and_a_named_list() {
        startKinds.forEach {
            assertTrue(
                arrays.containsKey("greetings_$it") && arrays.containsKey("greetings_${it}_named"),
            )
        }
        listKinds.forEach {
            assertTrue(
                arrays.containsKey("greetings_list_$it") &&
                    arrays.containsKey("greetings_list_${it}_named"),
            )
        }
    }

    @Test
    fun there_are_at_least_eighty_greeting_lines() {
        val total = greetingArrays().sumOf { it.size }

        assertTrue("greeting lines: $total", total >= 80)
    }

    @Test
    fun plain_lines_have_no_placeholder_and_named_lines_have_exactly_one() {
        arrays.filterKeys { it.startsWith("greetings_") }.forEach { (name, lines) ->
            val expected = if (name.endsWith("_named")) 1 else 0
            lines.forEach { assertEquals(it, expected, placeholders(it)) }
        }
    }

    @Test
    fun each_start_kind_has_three_or_four_suggestions() {
        startKinds.forEach { kind ->
            val count = arrays.getValue("suggestions_$kind").size
            assertTrue("suggestions_$kind: $count", count in 3..4)
        }
    }

    @Test
    fun list_kinds_have_no_suggestions() {
        assertTrue(listKinds.none { arrays.containsKey("suggestions_list_$it") })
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
