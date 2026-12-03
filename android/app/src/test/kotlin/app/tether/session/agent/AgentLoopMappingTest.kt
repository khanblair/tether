package app.tether.session.agent

import app.tether.core.generated.ApprovalKindView
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.PendingApprovalView
import app.tether.core.generated.PendingQuestionView
import app.tether.core.generated.QuestionOptionView
import app.tether.core.generated.QuestionView
import org.junit.Assert.assertEquals
import org.junit.Test

class AgentLoopMappingTest {
    @Test
    fun network_approval_keeps_the_core_kind() {
        val pending =
            PendingApprovalView(
                "network",
                ApprovalKindView.NETWORK_ACCESS,
                "run",
                "npm install\nproject\n" +
                    "This command needs the network. Allow network access for this project?",
            )

        assertEquals(
            app.tether.session.approval.ApprovalKind.NetworkAccess,
            pending.toApprovalUi().kind,
        )
    }

    @Test
    fun mapsStructuredQuestionListsAndOptionDescriptions() {
        val event =
            CoreEventView.QuestionAsked(
                "s1",
                "call-1",
                "Legacy question",
                emptyList(),
                false,
                listOf(
                    QuestionView(
                        header = "Login",
                        question = "How should login work?",
                        multiSelect = true,
                        options =
                            listOf(
                                QuestionOptionView("Ask each time", "Keeps control."),
                                QuestionOptionView("Save the choice", null),
                            ),
                        allowOther = true,
                    ),
                ),
            )

        assertEquals(
            QuestionUi(
                "call-1",
                listOf(
                    QuestionItemUi(
                        "Login",
                        "How should login work?",
                        true,
                        listOf(
                            OptionUi("Ask each time", "Keeps control."),
                            OptionUi("Save the choice", null),
                        ),
                        true,
                    ),
                ),
            ),
            event.toQuestionUi(),
        )
    }

    @Test
    fun mapsPendingQuestionStructuredList() {
        val pending =
            PendingQuestionView(
                "call-2",
                "Legacy question",
                emptyList(),
                false,
                listOf(QuestionView(null, "Pick one", false, emptyList(), false)),
            )

        assertEquals(
            QuestionUi(
                "call-2",
                listOf(QuestionItemUi(null, "Pick one", false, emptyList(), false)),
            ),
            pending.toQuestionUi(),
        )
    }

    @Test
    fun mapsOldSingleQuestionFieldsWhenStructuredListIsEmpty() {
        val event =
            CoreEventView.QuestionAsked(
                "s1",
                "call-3",
                "Pick one",
                listOf("A", "B"),
                true,
                emptyList(),
            )

        assertEquals(
            QuestionUi(
                "call-3",
                listOf(
                    QuestionItemUi(
                        null,
                        "Pick one",
                        false,
                        listOf(OptionUi("A", null), OptionUi("B", null)),
                        true,
                    ),
                ),
            ),
            event.toQuestionUi(),
        )
    }

    @Test
    fun buildsQuestionAnswerViewWithEveryField() {
        val answer = QuestionAnswerUi(listOf("A", "B"), "Custom", skipped = false)

        assertEquals(
            app.tether.core.generated.QuestionAnswerView(
                choices = listOf("A", "B"),
                text = "Custom",
                skipped = false,
            ),
            answer.toQuestionAnswerView(),
        )
    }
}
