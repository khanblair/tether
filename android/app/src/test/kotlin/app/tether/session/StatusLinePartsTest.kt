package app.tether.session

import org.junit.Assert.assertEquals
import org.junit.Test

class StatusLinePartsTest {
    @Test
    fun normalLineIsModelModeContextCost() {
        assertEquals(
            listOf(StatusPart.Model, StatusPart.Mode, StatusPart.Context, StatusPart.Cost),
            statusLineParts(hasContext = true, hasCost = true),
        )
    }

    @Test
    fun unknownContextIsLeftOut() {
        assertEquals(
            listOf(StatusPart.Model, StatusPart.Mode, StatusPart.Cost),
            statusLineParts(hasContext = false, hasCost = true),
        )
    }

    @Test
    fun unknownCostIsLeftOut() {
        assertEquals(
            listOf(StatusPart.Model, StatusPart.Mode, StatusPart.Context),
            statusLineParts(hasContext = true, hasCost = false),
        )
    }

    @Test
    fun modelDisplayNameIsUsedWhenTheModelIsListed() {
        val models = listOf(choice("claude-sonnet-5-5", "Sonnet 5.5"))
        assertEquals("Sonnet 5.5", modelDisplayName("claude-sonnet-5-5", models))
    }

    @Test
    fun modelIdIsUsedWhenTheModelIsNotListed() {
        assertEquals("claude-sonnet-5-5", modelDisplayName("claude-sonnet-5-5", emptyList()))
    }

    @Test
    fun theVendorPrefixIsCutFromTheStatusLineName() {
        assertEquals("DeepSeek V4.1 Flash", shortModelName("DeepSeek: DeepSeek V4.1 Flash"))
        assertEquals("Nano Banana 3", shortModelName("Google: Nano Banana 3"))
    }

    @Test
    fun aNameWithoutAPrefixIsKept() {
        assertEquals("Sonnet 5.5", shortModelName("Sonnet 5.5"))
        assertEquals("claude-sonnet-5-5", shortModelName("claude-sonnet-5-5"))
    }

    @Test
    fun aNameThatEndsAtTheColonIsKept() {
        assertEquals("Vendor: ", shortModelName("Vendor: "))
    }

    private fun choice(
        id: String,
        name: String,
    ) = ModelChoice(
        id = id,
        displayName = name,
        contextWindow = null,
        inputMicrosPerMillion = null,
        outputMicrosPerMillion = null,
        tools = null,
        images = null,
        reasoning = null,
    )
}
