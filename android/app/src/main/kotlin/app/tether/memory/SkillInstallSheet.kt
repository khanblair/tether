package app.tether.memory

import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.core.generated.ScanSeverityView
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/** The quarantine preview and explicit approval controls. */
@Composable
fun SkillInstallSheet(
    state: SkillInstallUiState,
    viewModel: SkillInstallViewModel,
    onDismiss: () -> Unit,
    onSamples: () -> Unit,
    onInstalled: () -> Unit,
) {
    val context = LocalContext.current
    val launcher =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            uri ?: return@rememberLauncherForActivityResult
            val path = copyZipToCache(context, uri)
            if (path != null) viewModel.previewZip(path)
        }
    LaunchedEffect(state.installedName) {
        if (state.installedName != null) {
            viewModel.clearInstalled()
            onInstalled()
        }
    }
    val preview = state.preview
    val blocked = preview?.findings?.any { it.severity == ScanSeverityView.BLOCK } == true
    TetherSheet(
        title = stringResource(R.string.skills_install_title),
        onDismiss = {
            viewModel.cancel()
            onDismiss()
        },
    ) {
        LazyColumn(
            modifier =
                Modifier
                    .weight(1f, fill = false)
                    .fillMaxWidth()
                    .padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            if (preview == null) {
                sourceItems(
                    state = state,
                    viewModel = viewModel,
                    onSamples = onSamples,
                    onPickZip = { launcher.launch(arrayOf("application/zip")) },
                )
            } else {
                item { PreviewContent(preview) }
                item {
                    Row(
                        horizontalArrangement = Arrangement.End,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        TetherTextButton(
                            label = stringResource(R.string.skills_install_cancel),
                            onClick = {
                                viewModel.cancel()
                                onDismiss()
                            },
                        )
                        PrimaryButton(
                            label = stringResource(R.string.skills_install_approve),
                            onClick = viewModel::approve,
                            enabled =
                                preview.canInstall &&
                                    !blocked &&
                                    state.phase != SkillInstallPhase.Installing,
                            loading = state.phase == SkillInstallPhase.Installing,
                        )
                    }
                }
            }
            state.problem?.let { problem ->
                item {
                    InlineBanner(
                        text = stringResource(problem.messageRes()),
                        tone = BannerTone.Danger,
                    )
                }
            }
            if (state.phase == SkillInstallPhase.Loading) {
                item {
                    Text(
                        stringResource(R.string.skills_install_loading),
                        color = TetherTheme.colors.text2,
                    )
                }
            }
        }
    }
}

/** The first step of the sheet: the sample gallery, then a link or pasted text to preview. */
private fun LazyListScope.sourceItems(
    state: SkillInstallUiState,
    viewModel: SkillInstallViewModel,
    onSamples: () -> Unit,
    onPickZip: () -> Unit,
) {
    item {
        ListRow(
            title = stringResource(R.string.skill_samples_title),
            subtitle = stringResource(R.string.skills_install_samples_body),
            onClick = {
                viewModel.cancel()
                onSamples()
            },
            trailing = {
                TetherIcon(
                    icon = TetherIcons.ChevronRight,
                    contentDescription = null,
                    tint = TetherTheme.colors.text2,
                    size = TetherSize.iconXs,
                )
            },
        )
    }
    if (state.pasting) {
        pasteItems(state, viewModel)
    } else {
        linkItems(state, viewModel, onPickZip)
    }
}

private fun LazyListScope.pasteItems(
    state: SkillInstallUiState,
    viewModel: SkillInstallViewModel,
) {
    item {
        AreaTextField(
            value = state.text,
            onValueChange = viewModel::onTextChange,
            label = stringResource(R.string.skills_install_paste_label),
            hint = stringResource(R.string.skills_install_paste_hint),
            mono = true,
            minLines = PASTE_MIN_LINES,
        )
    }
    item {
        Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
            PrimaryButton(
                label = stringResource(R.string.skills_install_preview),
                onClick = viewModel::previewText,
                enabled = state.text.isNotBlank() && state.phase != SkillInstallPhase.Loading,
            )
            TextButton(onClick = { viewModel.showPaste(false) }) {
                Text(stringResource(R.string.skills_install_use_link))
            }
        }
    }
}

private fun LazyListScope.linkItems(
    state: SkillInstallUiState,
    viewModel: SkillInstallViewModel,
    onPickZip: () -> Unit,
) {
    item {
        AreaTextField(
            value = state.url,
            onValueChange = viewModel::onUrlChange,
            label = stringResource(R.string.skills_install_url_label),
            hint = stringResource(R.string.skills_install_url_hint),
        )
    }
    item {
        Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
            PrimaryButton(
                label = stringResource(R.string.skills_install_preview),
                onClick = viewModel::previewUrl,
                enabled = state.url.isNotBlank() && state.phase != SkillInstallPhase.Loading,
            )
            TextButton(onClick = onPickZip) {
                Text(stringResource(R.string.skills_install_pick_zip))
            }
        }
    }
    item {
        SecondaryButton(
            label = stringResource(R.string.skills_install_paste),
            onClick = { viewModel.showPaste(true) },
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

private const val PASTE_MIN_LINES = 6

@Composable
private fun PreviewContent(preview: SkillInstallPreview) {
    val totalBytes = preview.files.sumOf { it.bytes }
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        Text(preview.name, color = TetherTheme.colors.text)
        Text(preview.description, color = TetherTheme.colors.text2)
        Text(preview.sourceLabel, color = TetherTheme.colors.text3)
        Text(
            stringResource(R.string.skills_install_size, totalBytes.toString()),
            color = TetherTheme.colors.text2,
        )
        Text(
            stringResource(R.string.skills_install_instruction_note),
            color = TetherTheme.colors.text2,
        )
        Text(stringResource(R.string.skills_install_files), color = TetherTheme.colors.text)
        preview.files.forEach { file ->
            Text(
                text = "${file.path} · ${file.bytes} B",
                color = TetherTheme.colors.text2,
                modifier = Modifier.heightIn(min = TetherSpace.space4),
            )
        }
        preview.findings.groupBy { it.severity }.forEach { (severity, findings) ->
            Text(stringResource(severity.labelRes()), color = TetherTheme.colors.text)
            findings.forEach { finding ->
                Text(
                    text = "${finding.path}:${finding.line}: ${finding.message}",
                    color = TetherTheme.colors.text2,
                )
            }
        }
    }
}

private fun ScanSeverityView.labelRes(): Int =
    when (this) {
        ScanSeverityView.INFO -> R.string.skills_install_scan_info
        ScanSeverityView.WARN -> R.string.skills_install_scan_warn
        ScanSeverityView.BLOCK -> R.string.skills_install_scan_block
    }

private fun copyZipToCache(
    context: Context,
    uri: android.net.Uri,
): String? =
    runCatching {
        val target = context.cacheDir.resolve("skill-install-${System.nanoTime()}.zip")
        context.contentResolver.openInputStream(uri)?.use { input ->
            target.outputStream().use { output -> input.copyTo(output) }
        } ?: return null
        target.absolutePath
    }.getOrNull()
