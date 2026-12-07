package app.tether.design.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.VisualTransformation
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace

/**
 * The form text field, shaped like the composer: a one-line field is a pill, and a field that
 * grows keeps a large soft corner. It has a sunken fill, like the drawer's search pill, and no
 * line at rest. The [label] sits above the field and never moves while the person types. An
 * accent line shows while the field has focus, and an error shows in the danger color with text
 * in [supportingText]. Placeholders show an example of real input. Every text input in the app
 * uses it; [TetherSearchField] and [SecretField] are variants.
 */
@Suppress("LongParameterList")
@Composable
fun TetherTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    readOnly: Boolean = false,
    textStyle: TextStyle = MaterialTheme.typography.bodyLarge,
    label: (@Composable () -> Unit)? = null,
    placeholder: (@Composable () -> Unit)? = null,
    leadingIcon: (@Composable () -> Unit)? = null,
    trailingIcon: (@Composable () -> Unit)? = null,
    supportingText: (@Composable () -> Unit)? = null,
    isError: Boolean = false,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    singleLine: Boolean = false,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE,
) {
    val interaction = remember { MutableInteractionSource() }
    val colors = tetherTextFieldColors()
    val oneLine = maxLines == 1
    val shape = RoundedCornerShape(if (oneLine) TetherRadius.full else TetherRadius.lg)
    val textColor = if (enabled) TetherTheme.colors.text else TetherTheme.colors.textDisabled
    val cursor = if (isError) TetherTheme.colors.danger else TetherTheme.colors.accentInk
    Column(modifier = modifier) {
        FieldLabel(label)
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = FIELD_MIN_HEIGHT),
            enabled = enabled,
            readOnly = readOnly,
            textStyle = textStyle.copy(color = textColor),
            cursorBrush = SolidColor(cursor),
            visualTransformation = visualTransformation,
            keyboardOptions = keyboardOptions,
            keyboardActions = keyboardActions,
            interactionSource = interaction,
            singleLine = oneLine,
            maxLines = maxLines,
            minLines = minLines,
            decorationBox = { inner ->
                OutlinedTextFieldDefaults.DecorationBox(
                    value = value,
                    innerTextField = inner,
                    enabled = enabled,
                    singleLine = oneLine,
                    visualTransformation = visualTransformation,
                    interactionSource = interaction,
                    isError = isError,
                    placeholder = placeholder,
                    leadingIcon = leadingIcon,
                    trailingIcon = trailingIcon,
                    colors = colors,
                    contentPadding =
                        OutlinedTextFieldDefaults.contentPadding(
                            start = TetherSpace.space5,
                            end =
                                if (trailingIcon ==
                                    null
                                ) {
                                    TetherSpace.space5
                                } else {
                                    TetherSpace.space2
                                },
                        ),
                    container = {
                        OutlinedTextFieldDefaults.Container(
                            enabled = enabled,
                            isError = isError,
                            interactionSource = interaction,
                            colors = colors,
                            shape = shape,
                        )
                    },
                )
            },
        )
        SupportingLine(supportingText)
    }
}

private val FIELD_MIN_HEIGHT = OutlinedTextFieldDefaults.MinHeight

@Composable
private fun FieldLabel(label: (@Composable () -> Unit)?) {
    if (label == null) return
    CompositionLocalProvider(
        LocalContentColor provides TetherTheme.colors.text2,
        LocalTextStyle provides MaterialTheme.typography.labelLarge,
    ) {
        Box(modifier = Modifier.padding(start = TetherSpace.space2, bottom = TetherSpace.space1)) {
            label()
        }
    }
}

@Composable
private fun SupportingLine(supportingText: (@Composable () -> Unit)?) {
    if (supportingText == null) return
    Box(modifier = Modifier.padding(start = TetherSpace.space5, top = TetherSpace.space1)) {
        supportingText()
    }
}

/**
 * The field colors: a sunken fill like the drawer's search pill, no line at rest, the accent line
 * while focused, and the danger line for an error.
 */
@Composable
internal fun tetherTextFieldColors() =
    OutlinedTextFieldDefaults.colors(
        focusedTextColor = TetherTheme.colors.text,
        unfocusedTextColor = TetherTheme.colors.text,
        disabledTextColor = TetherTheme.colors.textDisabled,
        errorTextColor = TetherTheme.colors.text,
        focusedContainerColor = TetherTheme.colors.surfaceSunken,
        unfocusedContainerColor = TetherTheme.colors.surfaceSunken,
        disabledContainerColor = TetherTheme.colors.surfaceSunken,
        errorContainerColor = TetherTheme.colors.surfaceSunken,
        focusedBorderColor = TetherTheme.colors.accentInk,
        unfocusedBorderColor = Color.Transparent,
        disabledBorderColor = Color.Transparent,
        errorBorderColor = TetherTheme.colors.danger,
        cursorColor = TetherTheme.colors.accentInk,
        errorCursorColor = TetherTheme.colors.danger,
        focusedPlaceholderColor = TetherTheme.colors.text3,
        unfocusedPlaceholderColor = TetherTheme.colors.text3,
        focusedSupportingTextColor = TetherTheme.colors.text2,
        unfocusedSupportingTextColor = TetherTheme.colors.text2,
        errorSupportingTextColor = TetherTheme.colors.danger,
    )
