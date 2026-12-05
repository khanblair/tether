package app.tether.settings.quality

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherSpace

/**
 * The sheet that edits one rule's limit. The field takes whole numbers only. Save checks the
 * value first, and a failed save keeps the sheet open with its reason and the old limit.
 * Reset to default removes the project's own limit.
 */
@Composable
internal fun QualityEditSheet(
    editor: QualityEditor,
    onTextChange: (String) -> Unit,
    onSave: () -> Unit,
    onReset: () -> Unit,
    onDismiss: () -> Unit,
) {
    val row = editor.row
    val threshold = row.threshold ?: return
    val text = QualityCatalog.textFor(row.ruleId)
    val name = text?.let { stringResource(it.nameRes) } ?: row.ruleId
    val description = text?.let { stringResource(it.descriptionRes) }.orEmpty()
    val unit = stringResource(threshold.unitRes)
    val inputError = editor.inputError
    val supporting =
        if (inputError != null) {
            stringResource(inputError.messageRes())
        } else {
            stringResource(R.string.quality_edit_default, threshold.defaultLimit, unit)
        }
    val sidePadding = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4)
    TetherSheet(title = name, onDismiss = onDismiss) {
        Text(
            text = description,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = sidePadding,
        )
        TetherTextField(
            value = editor.text,
            onValueChange = onTextChange,
            modifier = sidePadding,
            label = { Text(stringResource(R.string.quality_edit_limit_label)) },
            supportingText = { Text(supporting) },
            isError = inputError != null,
            singleLine = true,
            keyboardOptions =
                KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
        )
        editor.failure?.let { failure ->
            InlineBanner(
                text = stringResource(failure.messageRes()),
                tone = BannerTone.Danger,
                modifier = sidePadding,
            )
        }
        PrimaryButton(
            label = stringResource(R.string.quality_edit_save),
            onClick = onSave,
            modifier = sidePadding,
            enabled = !editor.saving,
            loading = editor.saving,
        )
        TetherTextButton(
            label = stringResource(R.string.quality_edit_reset),
            onClick = onReset,
            modifier = sidePadding,
            enabled = !editor.saving,
        )
        TetherTextButton(
            label = stringResource(R.string.quality_edit_cancel),
            onClick = onDismiss,
            modifier = sidePadding,
        )
    }
}
