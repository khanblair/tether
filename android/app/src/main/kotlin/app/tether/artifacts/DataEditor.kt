package app.tether.artifacts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SegmentedControl
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace
import kotlinx.coroutines.launch

internal const val QUERY_LIMIT = 500

/** Typed local data table, bounded query, import, and chart settings. */
@Composable
internal fun DataEditor(
    content: DataContent,
    artifactId: String,
    revision: Long,
    dirty: Boolean,
    gateway: ArtifactGateway,
    onChange: (ArtifactContent) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var importType by remember { mutableStateOf("csv") }
    var importFailed by remember { mutableStateOf(false) }
    var queryFailed by remember { mutableStateOf(false) }
    var filtered by remember(artifactId, revision) { mutableStateOf<DataContent?>(null) }
    val chartView = content.view == "chart"
    val chartViewLabel = stringResource(R.string.artifacts_editor_chart_view)
    val tableViewLabel = stringResource(R.string.artifacts_editor_table_view)
    val picker =
        rememberDataImportPicker(
            importKind = { importType },
            onImported = {
                onChange(it)
                importFailed = false
                filtered = null
            },
            onFailed = { importFailed = true },
        )
    val visible = filtered ?: content
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space3)) {
        DataImportButtons(
            onCsv = {
                importType = "csv"
                picker.launch(arrayOf("text/csv", "text/plain"))
            },
            onJson = {
                importType = "json"
                picker.launch(arrayOf("application/json", "text/plain"))
            },
        )
        if (importFailed) {
            InlineBanner(
                text = stringResource(R.string.artifacts_editor_import_failed),
                tone = BannerTone.Danger,
            )
        }
        ArtifactTextField(
            value = content.query,
            onValueChange = {
                onChange(content.copy(query = it))
                filtered = null
            },
            label = stringResource(R.string.artifacts_editor_query),
            modifier = Modifier.fillMaxWidth(),
        )
        PrimaryButton(
            label = stringResource(R.string.artifacts_editor_run_query),
            onClick = {
                scope.launch {
                    queryData(gateway, artifactId, content.query)
                        .onSuccess {
                            filtered = it
                            queryFailed = false
                        }.onFailure { queryFailed = true }
                }
            },
            enabled = !dirty,
            modifier = Modifier.fillMaxWidth(),
        )
        if (dirty) {
            Text(
                stringResource(R.string.artifacts_editor_save_to_query),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        }
        if (queryFailed) {
            InlineBanner(
                text = stringResource(R.string.artifacts_editor_query_failed),
                tone = BannerTone.Danger,
            )
        }
        SegmentedControl(
            options = listOf(false, true),
            selected = chartView,
            onSelect = { onChange(content.copy(view = viewName(it))) },
            label = { if (it) chartViewLabel else tableViewLabel },
        )
        if (chartView) {
            ChartEditor(content, visible, onChange)
        } else {
            DataTable(content, visible, filtered != null) { changed ->
                filtered = null
                onChange(changed)
            }
        }
    }
}

@Composable
private fun DataImportButtons(
    onCsv: () -> Unit,
    onJson: () -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_import_csv),
            onClick = onCsv,
        )
        TetherTextButton(
            label = stringResource(R.string.artifacts_editor_import_json),
            onClick = onJson,
        )
    }
}

private fun viewName(chart: Boolean): String = if (chart) "chart" else "table"

/** Runs the saved query in the Rust core. The result is a bounded row set for display only. */
private suspend fun queryData(
    gateway: ArtifactGateway,
    artifactId: String,
    query: String,
): Result<DataContent> =
    runCatching { gateway.filterData(artifactId, query, QUERY_LIMIT) }
        .mapCatching { ArtifactContent.fromJson(it) as DataContent }
