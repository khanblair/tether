package app.tether.design.components

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme

/**
 * A single-line search field, a pill with a leading search icon. A clear button named by
 * [clearLabel] appears only when [value] is not empty. [keyboardActions] handles the Search key.
 */
@Composable
fun TetherSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    clearLabel: String,
    modifier: Modifier = Modifier,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    TetherTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth(),
        singleLine = true,
        placeholder = {
            Text(
                text = placeholder,
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text3,
            )
        },
        leadingIcon = {
            TetherIcon(
                icon = TetherIcons.Search,
                contentDescription = null,
                tint = TetherTheme.colors.text2,
            )
        },
        trailingIcon =
            if (value.isNotEmpty()) {
                {
                    TetherIconButton(
                        icon = TetherIcons.X,
                        contentDescription = clearLabel,
                        onClick = { onValueChange("") },
                    )
                }
            } else {
                null
            },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = keyboardActions,
    )
}
