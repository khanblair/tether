package app.tether.storage

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace

/**
 * Whether the confirm button is on: not while a delete runs, not while it is blocked for a reason
 * the user cannot fix by typing, and only once the typed text matches the required text.
 */
internal fun confirmEnabledFor(
    busy: Boolean,
    blocked: Boolean,
    typed: String,
    required: String?,
): Boolean = !busy && !blocked && isConfirmed(typed, required)

/**
 * True when the typed text confirms the action. The typed text is trimmed and must equal
 * [required] exactly, so the match is case sensitive. A null [required] needs no typing.
 */
fun isConfirmed(
    typed: String,
    required: String?,
): Boolean = required == null || typed.trim() == required

/**
 * A confirmation for a destructive action, on a [TetherSheet]. [details] are short lines such as
 * what goes and what stays. With [requiredText] the user must type it before Confirm enables.
 * [failureText] shows in a danger banner and the sheet stays open for another try.
 * [confirmBlocked] turns the confirm button off for a reason the user cannot fix by typing, while
 * Cancel keeps working; [failureText] should say why.
 */
@Composable
fun ConfirmDestructiveSheet(
    title: String,
    body: String,
    details: List<String>,
    confirmLabel: String,
    cancelLabel: String,
    busy: Boolean,
    failureText: String?,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    requiredText: String? = null,
    confirmBlocked: Boolean = false,
) {
    var typed by rememberSaveable { mutableStateOf("") }
    val confirmEnabled = confirmEnabledFor(busy, confirmBlocked, typed, requiredText)
    TetherSheet(title = title, onDismiss = onDismiss) {
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
                color = TetherTheme.colors.text2,
            )
            details.forEach { line ->
                Text(
                    text = line,
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            }
            if (requiredText != null) {
                TypedConfirmation(
                    required = requiredText,
                    typed = typed,
                    enabled = !busy,
                    onTypedChange = { typed = it },
                )
            }
            if (failureText != null) {
                InlineBanner(text = failureText, tone = BannerTone.Danger)
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                TetherTextButton(
                    label = cancelLabel,
                    onClick = onDismiss,
                    enabled = !busy,
                )
                TetherTextButton(
                    label = confirmLabel,
                    onClick = onConfirm,
                    tone = TextButtonTone.Danger,
                    enabled = confirmEnabled,
                )
            }
        }
    }
}

/** The prompt and the field for the typed confirmation. Styled like the other sheet fields. */
@Composable
private fun TypedConfirmation(
    required: String,
    typed: String,
    enabled: Boolean,
    onTypedChange: (String) -> Unit,
) {
    Text(
        text = stringResource(R.string.storage_confirm_prompt, required),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
    OutlinedTextField(
        value = typed,
        onValueChange = onTypedChange,
        modifier = Modifier.fillMaxWidth(),
        enabled = enabled,
        singleLine = true,
        shape = RoundedCornerShape(TetherRadius.sm),
        colors =
            OutlinedTextFieldDefaults.colors(
                focusedBorderColor = TetherTheme.colors.accentInk,
                unfocusedBorderColor = TetherTheme.colors.lineInput,
            ),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
    )
}
