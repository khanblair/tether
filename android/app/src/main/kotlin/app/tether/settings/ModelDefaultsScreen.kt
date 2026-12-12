package app.tether.settings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.components.ShowMoreRow
import app.tether.design.components.TetherSheet
import app.tether.design.components.hiddenBeyond
import app.tether.design.components.limitedTo
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSpace
import app.tether.home.showMoreLabel
import app.tether.providers.providerNameRes
import app.tether.session.ThinkingEffort
import app.tether.session.labelRes

/** The app default model, the review model, and the per-project models. */
@Composable
fun ModelDefaultsScreen(
    viewModel: ModelDefaultsViewModel,
    onBack: () -> Unit,
    onOpenProviders: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    SettingsPage(title = stringResource(R.string.settings_area_models_title), onBack = onBack) {
        if (state.failed) {
            InlineBanner(
                text = stringResource(R.string.settings_area_models_failed),
                tone = BannerTone.Danger,
            )
        }
        SectionTitle(text = stringResource(R.string.settings_area_models_defaults))
        ListGroup {
            ListRow(
                title = stringResource(R.string.settings_area_default_model),
                subtitle =
                    state.appDefault?.modelId
                        ?: stringResource(R.string.settings_area_default_model_unset),
                trailing = { ChevronTrailing() },
                onClick = { viewModel.open(ModelTarget.App) },
            )
            ListRow(
                title = stringResource(R.string.settings_area_thinking_effort),
                subtitle = stringResource(state.effort.settingsLabelRes()),
                trailing = { ChevronTrailing() },
                onClick = viewModel::openEffort,
            )
            ListRow(
                title = stringResource(R.string.settings_review_model),
                subtitle =
                    state.reviewModel?.let { model ->
                        "${stringResource(providerNameRes(model.provider))} · ${model.modelId}"
                    } ?: stringResource(R.string.settings_review_model_same),
                trailing = { ChevronTrailing() },
                onClick = viewModel::openReview,
            )
            NotAvailableRow(
                title = stringResource(R.string.settings_area_summary_model),
                explanation = stringResource(R.string.settings_area_summary_model_na),
            )
        }
        if (state.projects.isNotEmpty()) {
            SectionTitle(text = stringResource(R.string.settings_area_models_per_project))
            ListGroup {
                state.projects.forEach { row ->
                    ListRow(
                        title = row.name,
                        subtitle =
                            row.model?.modelId
                                ?: stringResource(R.string.settings_area_uses_app_default),
                        trailing = { ChevronTrailing() },
                        onClick = { viewModel.open(ModelTarget.Project(row.id, row.name)) },
                    )
                }
            }
        }
    }
    state.picking?.let { target ->
        ModelPickSheet(
            target = target,
            state = state,
            onPick = viewModel::choose,
            onOpenProviders = onOpenProviders,
            onDismiss = viewModel::close,
        )
    }
    if (state.pickingEffort) {
        EffortPickSheet(
            current = state.effort,
            onPick = viewModel::chooseEffort,
            onDismiss = viewModel::close,
        )
    }
}

/** The app default thinking effort. Null is the model default, which says so in words. */
private fun ThinkingEffort?.settingsLabelRes(): Int =
    if (this == null) R.string.settings_area_effort_model_default else labelRes()

/** The picker: the model default and the three levels. Saving it sets the app default. */
@Composable
private fun EffortPickSheet(
    current: ThinkingEffort?,
    onPick: (ThinkingEffort?) -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(
        title = stringResource(R.string.settings_area_thinking_effort),
        onDismiss = onDismiss,
    ) {
        ListGroup {
            (listOf(null) + ThinkingEffort.entries).forEach { effort ->
                ListRow(
                    title = stringResource(effort.settingsLabelRes()),
                    trailing = selectedTrailing(effort == current),
                    onClick = { onPick(effort) },
                )
            }
        }
    }
}

/** The picker: the saved models of every provider with a key, grouped by provider. */
@Composable
private fun ModelPickSheet(
    target: ModelTarget,
    state: ModelDefaultsUiState,
    onPick: (DefaultModel?) -> Unit,
    onOpenProviders: () -> Unit,
    onDismiss: () -> Unit,
) {
    val current =
        when (target) {
            ModelTarget.App -> state.appDefault
            is ModelTarget.Project -> state.projects.firstOrNull { it.id == target.id }?.model
            ModelTarget.Review -> state.reviewModel?.let { DefaultModel(it.provider, it.modelId) }
        }
    TetherSheet(
        title =
            stringResource(
                if (target == ModelTarget.Review) {
                    R.string.settings_review_model_picker
                } else {
                    R.string.settings_area_default_model
                },
            ),
        onDismiss = onDismiss,
    ) {
        Column(
            modifier =
                Modifier
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = TetherSpace.space2),
        ) {
            if (state.providers.isEmpty()) {
                Text(
                    text = stringResource(R.string.settings_area_models_none),
                    style = MaterialTheme.typography.bodyMedium,
                    color = TetherTheme.colors.text2,
                    modifier = Modifier.fillMaxWidth(),
                )
                Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    PrimaryButton(
                        label = stringResource(R.string.settings_area_open_providers),
                        onClick = onOpenProviders,
                    )
                }
            }
            if (target is ModelTarget.Project) {
                ListGroup {
                    ListRow(
                        title = stringResource(R.string.settings_area_uses_app_default),
                        trailing = selectedTrailing(current == null),
                        onClick = { onPick(null) },
                    )
                }
            }
            state.providers.forEach { group -> ProviderGroup(group, current, onPick) }
        }
    }
}

/** How many models of one provider show before Show more. */
private const val MODELS_SHOWN = 6

@Composable
private fun ProviderGroup(
    group: ProviderModels,
    current: DefaultModel?,
    onPick: (DefaultModel?) -> Unit,
) {
    SectionTitle(text = stringResource(providerNameRes(group.provider)))
    // A catalog can list hundreds of models, so a long one starts collapsed. It starts open when
    // the chosen model would be hidden, so the choice is never out of sight.
    val chosenIndex =
        group.models.indexOfFirst { current?.provider == it.provider && current.modelId == it.id }
    var expanded by rememberSaveable(group.provider) {
        mutableStateOf(chosenIndex >= MODELS_SHOWN)
    }
    val hidden = group.models.hiddenBeyond(MODELS_SHOWN)
    ListGroup {
        group.models.limitedTo(MODELS_SHOWN, expanded).forEach { model ->
            val selected = current?.provider == model.provider && current.modelId == model.id
            ListRow(
                title = model.displayName,
                subtitle = model.id,
                trailing = selectedTrailing(selected),
                onClick = { onPick(DefaultModel(model.provider, model.id)) },
            )
        }
        if (hidden > 0) {
            HorizontalDivider(thickness = TetherBorder.hairline, color = TetherTheme.colors.line)
            ShowMoreRow(
                label = showMoreLabel(expanded, hidden),
                expanded = expanded,
                onClick = { expanded = !expanded },
            )
        }
    }
}
