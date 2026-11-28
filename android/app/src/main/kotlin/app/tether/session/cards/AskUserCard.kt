package app.tether.session.cards

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.AgentLoopFailure
import app.tether.session.agent.QuestionAnswerUi
import app.tether.session.agent.QuestionItemUi
import app.tether.session.agent.QuestionUi

/** The question form card, with one set of controls for every question. */
@Composable
fun AskUserCard(
    question: QuestionUi,
    answers: List<QuestionAnswerUi>?,
    selections: List<QuestionSelectionUi>,
    busy: Boolean,
    failure: AgentLoopFailure?,
    onOption: (Int, String) -> Unit,
    onOther: (Int) -> Unit,
    onOtherText: (Int, String) -> Unit,
    onSubmit: () -> Unit,
    onDecide: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherRadius.md)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .background(colors.surface, shape)
                .border(TetherBorder.hairline, colors.line, shape)
                .padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        Text(
            text = stringResource(R.string.cards_ask_title),
            style = MaterialTheme.typography.bodySmall,
            color = colors.text2,
        )
        if (answers == null) {
            QuestionForm(
                questions = question.questions,
                selections = selections,
                busy = busy,
                onOption = onOption,
                onOther = onOther,
                onOtherText = onOtherText,
                onSubmit = onSubmit,
                onDecide = onDecide,
            )
        } else {
            AnsweredForm(question, answers)
        }
        if (failure != null) {
            InlineBanner(text = stringResource(failure.messageRes()), tone = BannerTone.Danger)
        }
    }
}

@Composable
private fun AnsweredForm(
    question: QuestionUi,
    answers: List<QuestionAnswerUi>,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        Text(
            text = stringResource(R.string.cards_ask_answered),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text3,
        )
        question.questions.forEachIndexed { index, item ->
            AnsweredQuestion(item, answers.getOrNull(index))
        }
    }
}

@Composable
private fun AnsweredQuestion(
    question: QuestionItemUi,
    answer: QuestionAnswerUi?,
) {
    val colors = TetherTheme.colors
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .background(colors.surfaceSunken, RoundedCornerShape(TetherRadius.sm))
                .padding(TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        question.header?.takeIf { it.isNotBlank() }?.let { TetherChip(label = it) }
        Text(text = question.question, style = MaterialTheme.typography.bodyMedium)
        if (answer?.skipped == true) {
            Text(
                text = stringResource(R.string.cards_ask_decide),
                style = MaterialTheme.typography.bodyLarge,
                color = colors.text,
            )
        } else {
            answer?.choices?.takeIf { it.isNotEmpty() }?.let {
                Text(
                    text = it.joinToString(),
                    style = MaterialTheme.typography.bodyLarge,
                    color = colors.text,
                )
            }
            answer?.text?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyLarge,
                    color = colors.text,
                )
            }
        }
    }
}
