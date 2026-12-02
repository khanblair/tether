package app.tether.artifacts

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class ArtifactImportTest {
    @Test
    fun csvKeepsQuotedCommasAndDoubledQuotes() {
        val data = parseCsvData("name,note\n\"Smith, J\",\"say \"\"hi\"\"\"\n")

        assertEquals(listOf("name", "note"), data.columns)
        assertEquals(
            listOf(
                DataValue(DataType.Text, "Smith, J"),
                DataValue(DataType.Text, "say \"hi\""),
            ),
            data.rows.single(),
        )
    }

    @Test
    fun csvAcceptsCrlfAndEmbeddedNewlinesInsideQuotes() {
        val data = parseCsvData("a,b\r\n\"line one\nline two\",2\r\n3,4\r\n")

        assertEquals(listOf("a", "b"), data.columns)
        assertEquals(2, data.rows.size)
        assertEquals("line one\nline two", data.rows[0][0].text)
        assertEquals("4", data.rows[1][1].text)
    }

    @Test
    fun csvTurnsBlankCellsIntoNull() {
        val data = parseCsvData("a,b\n,x\n")

        assertEquals(DataValue(DataType.Null, ""), data.rows.single()[0])
        assertEquals(DataValue(DataType.Text, "x"), data.rows.single()[1])
    }

    @Test
    fun csvTypesNumbersAndBooleans() {
        val data = parseCsvData("n,flag,label\n3.5,TRUE,false-ish\n-2,False,\n")

        assertEquals(
            listOf(
                DataValue(DataType.Number, "3.5"),
                DataValue(DataType.Boolean, "true"),
                DataValue(DataType.Text, "false-ish"),
            ),
            data.rows[0],
        )
        assertEquals(
            listOf(
                DataValue(DataType.Number, "-2"),
                DataValue(DataType.Boolean, "false"),
                DataValue(DataType.Null, ""),
            ),
            data.rows[1],
        )
    }

    @Test
    fun csvPadsShortRowsWithNull() {
        val data = parseCsvData("a,b,c\n1\n")

        assertEquals(
            listOf(
                DataValue(DataType.Number, "1"),
                DataValue(DataType.Null, ""),
                DataValue(DataType.Null, ""),
            ),
            data.rows.single(),
        )
    }

    @Test
    fun csvRejectsUnbalancedQuote() {
        assertThrows(IllegalArgumentException::class.java) {
            parseCsvData("a\n\"open")
        }
    }

    @Test
    fun csvRejectsMoreRowsThanTheCap() {
        val text = "a\n" + "1\n".repeat(10_000)

        assertThrows(IllegalArgumentException::class.java) {
            parseCsvData(text)
        }
    }

    @Test
    fun csvRejectsTextOverTheCharacterCap() {
        val text = "a\n" + "1".repeat(MAX_IMPORT_CHARS)

        assertThrows(IllegalArgumentException::class.java) {
            parseCsvData(text)
        }
    }

    @Test
    fun jsonArrayOfObjectsUsesFirstObjectKeysAsColumns() {
        val data =
            parseJsonData(
                """
                [{"name":"a","n":1,"ok":true,"x":null},
                 {"name":"b","n":2.5,"ok":false,"x":"t"}]
                """.trimIndent(),
            )

        // Key order is not part of the contract, so look up cells by column name.
        assertEquals(setOf("name", "n", "ok", "x"), data.columns.toSet())
        assertEquals(2, data.rows.size)

        fun cell(
            row: Int,
            column: String,
        ): DataValue = data.rows[row][data.columns.indexOf(column)]

        assertEquals(DataValue(DataType.Text, "a"), cell(0, "name"))
        assertEquals(DataValue(DataType.Number, "1"), cell(0, "n"))
        assertEquals(DataValue(DataType.Boolean, "true"), cell(0, "ok"))
        assertEquals(DataValue(DataType.Null, ""), cell(0, "x"))
        assertEquals(DataValue(DataType.Number, "2.5"), cell(1, "n"))
        assertEquals(DataValue(DataType.Boolean, "false"), cell(1, "ok"))
        assertEquals(DataValue(DataType.Text, "t"), cell(1, "x"))
    }

    @Test
    fun jsonObjectWithColumnsAndArrayRows() {
        val data =
            parseJsonData(
                """{"columns":["city","pop"],"rows":[["Kampala",1700000],["Gulu",null]]}""",
            )

        assertEquals(listOf("city", "pop"), data.columns)
        assertEquals(
            listOf(
                listOf(DataValue(DataType.Text, "Kampala"), DataValue(DataType.Number, "1700000")),
                listOf(DataValue(DataType.Text, "Gulu"), DataValue(DataType.Null, "")),
            ),
            data.rows,
        )
    }

    @Test
    fun jsonRowMissingAKeyBecomesNull() {
        val data = parseJsonData("""[{"a":1,"b":2},{"a":3}]""")

        assertEquals(DataValue(DataType.Null, ""), data.rows[1][1])
        assertEquals(DataValue(DataType.Number, "3"), data.rows[1][0])
    }

    @Test
    fun jsonRejectsTextOverTheCharacterCap() {
        val text = "[" + "1,".repeat(MAX_IMPORT_CHARS / 2) + "1]"

        assertThrows(IllegalArgumentException::class.java) {
            parseJsonData(text)
        }
    }
}
