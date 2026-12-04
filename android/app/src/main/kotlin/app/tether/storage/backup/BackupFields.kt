package app.tether.storage.backup

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRadius

/** A passphrase field. The text is hidden and the keyboard is the password one. */
@Composable
fun PassphraseField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(text = label) },
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        shape = RoundedCornerShape(TetherRadius.sm),
        colors =
            OutlinedTextFieldDefaults.colors(
                focusedBorderColor = TetherTheme.colors.accentInk,
                unfocusedBorderColor = TetherTheme.colors.lineInput,
            ),
    )
}
