package app.tether.session.cards

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherChip
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.session.agent.OptionUi
import app.tether.session.agent.QuestionItemUi

/** Draws all questions and the two actions in the open question form. */
@Composable
internal fun QuestionForm(
    questions: List<QuestionItemUi>,
    selections: List<QuestionSelectionUi>,
    busy: Boolean,
    onOption: (Int, String) -> Unit,
    onOther: (Int) -> Unit,
    onOtherText: (Int, String) -> Unit,
    onSubmit: () -> Unit,
    onDecide: () -> Unit,
) {
    val submitDescription = stringResource(R.string.cards_ask_submit_content_description)
    val decideDescription = stringResource(R.string.cards_ask_decide_content_description)
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space6)) {
        questions.forEachIndexed { index, question ->
            QuestionSection(
                question = question,
                selection = selections.getOrElse(index) { QuestionSelectionUi() },
                busy = busy,
                onOption = { onOption(index, it) },
                onOther = { onOther(index) },
                onOtherText = { onOtherText(index, it) },
            )
        }
        PrimaryButton(
            label = stringResource(R.string.cards_ask_submit),
            onClick = onSubmit,
            modifier =
                Modifier
                    .fillMaxWidth()
                    .semantics {
                        contentDescription = submitDescription
                    },
            enabled = !busy && canSubmit(questions, selections),
            loading = busy,
        )
        TetherTextButton(
            label = stringResource(R.string.cards_ask_decide),
            onClick = onDecide,
            modifier =
                Modifier
                    .fillMaxWidth()
                    .semantics {
                        contentDescription = decideDescription
                    },
            enabled = !busy,
        )
    }
}

@Composable
private fun QuestionSection(
    question: QuestionItemUi,
    selection: QuestionSelectionUi,
    busy: Boolean,
    onOption: (String) -> Unit,
    onOther: () -> Unit,
    onOtherText: (String) -> Unit,
) {
    val questionDescription =
        stringResource(R.string.cards_ask_question_content_description, question.question)
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        question.header?.takeIf { it.isNotBlank() }?.let { TetherChip(label = it) }
        Text(
            text = question.question,
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text,
        )
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .semantics {
                        contentDescription = questionDescription
                    },
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
        ) {
            question.options.forEach { option ->
                OptionRow(
                    question = question,
                    option = option,
                    selected = option.label in selection.choices,
                    busy = busy,
                    onClick = { onOption(option.label) },
                )
            }
            if (question.allowOther) {
                OtherRow(
                    question = question,
                    selection = selection,
                    busy = busy,
                    onToggle = onOther,
                    onTextChange = onOtherText,
                )
            }
        }
    }
}

@Composable
private fun OptionRow(
    question: QuestionItemUi,
    option: OptionUi,
    selected: Boolean,
    busy: Boolean,
    onClick: () -> Unit,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherRadius.sm)
    val choiceModifier =
        if (question.multiSelect) {
            Modifier.toggleable(
                value = selected,
                enabled = !busy,
                role = Role.Checkbox,
                onValueChange = { onClick() },
            )
        } else {
            Modifier.selectable(
                selected = selected,
                enabled = !busy,
                role = Role.RadioButton,
                onClick = onClick,
            )
        }
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = TetherSize.touchMin)
                .clip(shape)
                .background(if (selected) colors.accentSoft else Color.Transparent, shape)
                .then(choiceModifier)
                .padding(horizontal = TetherSpace.space2, vertical = TetherSpace.space2),
        verticalAlignment = Alignment.Top,
    ) {
        ChoiceIndicator(multiSelect = question.multiSelect, selected = selected)
        Column(
            modifier = Modifier.padding(start = TetherSpace.space2),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space0_5),
        ) {
            Text(
                text = option.label,
                style = MaterialTheme.typography.bodyMedium,
                color = if (busy) colors.textDisabled else colors.text,
            )
            option.description?.takeIf { it.isNotBlank() }?.let {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodySmall,
                    color = colors.text2,
                )
            }
        }
    }
}

@Composable
private fun OtherRow(
    question: QuestionItemUi,
    selection: QuestionSelectionUi,
    busy: Boolean,
    onToggle: () -> Unit,
    onTextChange: (String) -> Unit,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherRadius.sm)
    val selected = selection.otherSelected
    val otherDescription = stringResource(R.string.cards_ask_other_content_description)
    val choiceModifier =
        if (question.multiSelect) {
            Modifier.toggleable(
                value = selected,
                enabled = !busy,
                role = Role.Checkbox,
                onValueChange = { onToggle() },
            )
        } else {
            Modifier.selectable(
                selected = selected,
                enabled = !busy,
                role = Role.RadioButton,
                onClick = onToggle,
            )
        }
    Column {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TetherSize.touchMin)
                    .clip(shape)
                    .background(if (selected) colors.accentSoft else Color.Transparent, shape)
                    .then(choiceModifier)
                    .padding(horizontal = TetherSpace.space2, vertical = TetherSpace.space2)
                    .semantics {
                        contentDescription = otherDescription
                    },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ChoiceIndicator(multiSelect = question.multiSelect, selected = selected)
            Text(
                text = stringResource(R.string.cards_ask_other),
                style = MaterialTheme.typography.bodyMedium,
                color = if (busy) colors.textDisabled else colors.text,
                modifier = Modifier.padding(start = TetherSpace.space2),
            )
        }
        if (selected) {
            OtherField(
                text = selection.otherText,
                busy = busy,
                onTextChange = onTextChange,
            )
        }
    }
}

@Composable
private fun OtherField(
    text: String,
    busy: Boolean,
    onTextChange: (String) -> Unit,
) {
    OutlinedTextField(
        value = text,
        onValueChange = onTextChange,
        modifier = Modifier.fillMaxWidth(),
        enabled = !busy,
        label = { Text(text = stringResource(R.string.cards_ask_other)) },
        placeholder = { Text(text = stringResource(R.string.cards_ask_hint)) },
        shape = RoundedCornerShape(TetherRadius.sm),
        supportingText = {
            if (text.length >= ANSWER_COUNTER_FROM) {
                Text(
                    text =
                        stringResource(
                            R.string.cards_ask_counter,
                            text.length,
                            ANSWER_MAX_CHARS,
                        ),
                )
            }
        },
    )
}

@Composable
private fun ChoiceIndicator(
    multiSelect: Boolean,
    selected: Boolean,
) {
    if (multiSelect) CheckboxIndicator(selected) else RadioIndicator(selected)
}

@Composable
private fun RadioIndicator(selected: Boolean) {
    val colors = TetherTheme.colors
    Box(
        modifier =
            Modifier
                .size(TetherSize.iconS)
                .border(
                    TetherBorder.input,
                    if (selected) colors.accentInk else colors.lineInput,
                    CircleShape,
                ),
        contentAlignment = Alignment.Center,
    ) {
        if (selected) {
            Box(
                modifier =
                    Modifier
                        .size(TetherSpace.space2)
                        .background(colors.accentInk, CircleShape),
            )
        }
    }
}

@Composable
private fun CheckboxIndicator(selected: Boolean) {
    val colors = TetherTheme.colors
    Box(
        modifier =
            Modifier
                .size(TetherSize.iconS)
                .clip(RoundedCornerShape(TetherRadius.xs))
                .background(
                    if (selected) colors.accent else Color.Transparent,
                    RoundedCornerShape(TetherRadius.xs),
                ).border(
                    TetherBorder.input,
                    if (selected) colors.accent else colors.lineInput,
                    RoundedCornerShape(TetherRadius.xs),
                ),
        contentAlignment = Alignment.Center,
    ) {
        if (selected) {
            TetherIcon(
                icon = TetherIcons.CircleCheck,
                contentDescription = null,
                tint = colors.onAccent,
                size = TetherSize.iconXs,
            )
        }
    }
}
