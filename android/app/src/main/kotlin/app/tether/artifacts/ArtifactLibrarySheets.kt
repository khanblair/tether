package app.tether.artifacts

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherSpace

@Composable
internal fun NewArtifactSheet(
    model: ArtifactLibraryViewModel,
    onDismiss: () -> Unit,
    onOpenArtifact: (String) -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifacts_choose_type), onDismiss = onDismiss) {
        ArtifactKind.entries.forEach { kind ->
            val title = stringResource(kind.newTitleRes())
            val sheetName = stringResource(R.string.artifacts_editor_default_sheet)
            val columnName = stringResource(R.string.artifacts_editor_default_column)
            ListRow(
                title = stringResource(kind.labelRes()),
                leading = { ArtifactKindIcon(kind) },
                onClick = {
                    onDismiss()
                    model.createBlank(
                        kind,
                        title,
                        ArtifactContent.blank(kind, sheetName, columnName),
                        onOpenArtifact,
                    )
                },
            )
        }
    }
}

@Composable
internal fun SortSheet(
    model: ArtifactLibraryViewModel,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.artifacts_sort), onDismiss = onDismiss) {
        ArtifactSort.entries.forEach { sort ->
            ListRow(
                title = stringResource(sortLabelRes(sort)),
                onClick = {
                    model.setSort(sort)
                    onDismiss()
                },
            )
        }
    }
}

internal fun sortLabelRes(sort: ArtifactSort): Int =
    when (sort) {
        ArtifactSort.Recent -> R.string.artifacts_sort_recent
        ArtifactSort.Title -> R.string.artifacts_sort_title
    }

@Composable
internal fun ArtifactActionsSheet(
    artifact: ArtifactSummary,
    onDismiss: () -> Unit,
    onRename: () -> Unit,
    onDuplicate: () -> Unit,
    onDelete: () -> Unit,
) {
    TetherSheet(title = artifact.title, onDismiss = onDismiss) {
        ListRow(title = stringResource(R.string.artifacts_rename), onClick = onRename)
        ListRow(title = stringResource(R.string.artifacts_duplicate), onClick = onDuplicate)
        ListRow(
            title = stringResource(R.string.artifacts_delete),
            danger = true,
            onClick = onDelete,
        )
    }
}

@Composable
internal fun RenameSheet(
    title: String,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    var value by remember(title) { mutableStateOf(title) }
    TetherSheet(title = stringResource(R.string.artifacts_rename), onDismiss = onDismiss) {
        ArtifactTextField(
            value = value,
            onValueChange = { value = it },
            label = stringResource(R.string.artifacts_name),
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            isError = value.isBlank(),
        )
        PrimaryButton(
            label = stringResource(R.string.artifacts_save),
            onClick = { onSave(value.trim()) },
            enabled = value.isNotBlank() && value.trim() != title,
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
        )
    }
}

@Composable
internal fun DeleteArtifactSheet(
    artifact: ArtifactSummary,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    TetherSheet(
        title = stringResource(R.string.artifacts_delete_title, artifact.title),
        onDismiss = onDismiss,
    ) {
        Text(
            text = stringResource(R.string.artifacts_delete_body),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        Row(modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4)) {
            TetherTextButton(label = stringResource(R.string.artifacts_cancel), onClick = onDismiss)
            Spacer(Modifier.weight(1f))
            TetherTextButton(
                label = stringResource(R.string.artifacts_delete),
                tone = TextButtonTone.Danger,
                onClick = onConfirm,
            )
        }
    }
}

@Composable
internal fun TemplatePreviewSheet(
    template: ArtifactTemplate,
    busy: Boolean,
    onDismiss: () -> Unit,
    onUse: () -> Unit,
) {
    TetherSheet(title = template.title, onDismiss = onDismiss) {
        Text(
            text = template.description,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        Text(
            text = ArtifactContent.preview(template.payloadJson),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text,
            modifier = Modifier.padding(TetherSpace.space4),
        )
        PrimaryButton(
            label = stringResource(R.string.artifacts_use_template),
            onClick = onUse,
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            enabled = !busy,
        )
    }
}
