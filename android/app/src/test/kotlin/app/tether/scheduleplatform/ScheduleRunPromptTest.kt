package app.tether.scheduleplatform

import app.tether.core.generated.ProjectUsageView
import org.junit.Assert.assertEquals
import org.junit.Test

class ScheduleRunPromptTest {
    @Test
    fun ordinary_prompt_ends_with_the_source_rule() {
        assertEquals(
            "Summarize issues\n\n$SOURCE_INSTRUCTION",
            groundedPromptText("Summarize issues", usageFacts = null),
        )
    }

    @Test
    fun weekly_cost_prompt_puts_usage_facts_before_the_source_rule() {
        assertEquals(
            "Cost report\n\nfacts here\n\n$SOURCE_INSTRUCTION",
            groundedPromptText("Cost report", usageFacts = "facts here"),
        )
    }

    @Test
    fun missing_usage_says_none_was_recorded() {
        assertEquals(
            "No recorded usage for this project in the last seven display days.",
            usageFactsText(null),
        )
    }

    @Test
    fun recorded_usage_lists_tokens_and_cost() {
        val usage =
            ProjectUsageView(
                projectId = "project",
                projectName = "Project",
                tokensIn = 10uL,
                tokensOut = 20uL,
                costMicros = 30uL,
            )
        assertEquals(
            "Recorded local usage for this project in the last seven display days: " +
                "input tokens 10, output tokens 20, cost 30 USD micros.",
            usageFactsText(usage),
        )
    }
}
