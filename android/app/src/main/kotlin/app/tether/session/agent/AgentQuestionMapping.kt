package app.tether.session.agent

import app.tether.core.generated.CoreEventView
import app.tether.core.generated.PendingQuestionView
import app.tether.core.generated.QuestionView

internal fun QuestionView.toQuestionItemUi(): QuestionItemUi =
    QuestionItemUi(
        header = header,
        question = question,
        multiSelect = multiSelect,
        options = options.map { OptionUi(it.label, it.description) },
        allowOther = allowOther,
    )

private fun legacyQuestion(
    question: String,
    options: List<String>,
    allowFreeText: Boolean,
): QuestionItemUi =
    QuestionItemUi(
        header = null,
        question = question,
        multiSelect = false,
        options = options.map { OptionUi(it, null) },
        allowOther = allowFreeText,
    )

private fun structuredQuestions(
    questions: List<QuestionView>,
    question: String,
    options: List<String>,
    allowFreeText: Boolean,
): List<QuestionItemUi> =
    questions.map { it.toQuestionItemUi() }.ifEmpty {
        listOf(legacyQuestion(question, options, allowFreeText))
    }

internal fun PendingQuestionView.toQuestionUi(): QuestionUi =
    QuestionUi(
        toolCallId = toolCallId,
        questions = structuredQuestions(questions, question, options, allowFreeText),
    )

/** Maps a question the agent asked during the turn. */
internal fun CoreEventView.QuestionAsked.toQuestionUi(): QuestionUi =
    QuestionUi(
        toolCallId = toolCallId,
        questions = structuredQuestions(questions, question, options, allowFreeText),
    )
