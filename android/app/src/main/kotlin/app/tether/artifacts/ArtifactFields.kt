package app.tether.artifacts

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRadius

@Composable
fun ArtifactTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    keyboardType: KeyboardType = KeyboardType.Text,
    isError: Boolean = false,
    enabled: Boolean = true,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        modifier = modifier,
        singleLine = singleLine,
        textStyle = MaterialTheme.typography.bodyLarge,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
        isError = isError,
        enabled = enabled,
        shape = RoundedCornerShape(TetherRadius.sm),
        colors =
            OutlinedTextFieldDefaults.colors(
                focusedTextColor = TetherTheme.colors.text,
                unfocusedTextColor = TetherTheme.colors.text,
                focusedContainerColor = TetherTheme.colors.surface,
                unfocusedContainerColor = TetherTheme.colors.surface,
                focusedBorderColor = TetherTheme.colors.accent,
                unfocusedBorderColor = TetherTheme.colors.lineInput,
                cursorColor = TetherTheme.colors.accent,
                errorBorderColor = TetherTheme.colors.danger,
            ),
    )
}
