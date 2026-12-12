package app.tether.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import app.tether.core.generated.ProviderView
import app.tether.di.AppModule
import app.tether.home.HOME_MODE_SCOPE_RES
import app.tether.home.HomeMenuSheet
import app.tether.home.StartModelViewModel
import app.tether.home.homeMenuTitleRes
import app.tether.session.ModeSheet
import app.tether.session.ModeSheetState
import app.tether.session.ModelSheet
import app.tether.session.SessionMode
import app.tether.session.SessionStartPreview
import app.tether.session.StartChoice
import app.tether.settings.DefaultModel
import app.tether.settings.rememberPickedMode
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Keeps the model and mode picked on Home across a recreation of the screen. */
internal val StartChoiceSaver: Saver<StartChoice, List<String>> =
    Saver(
        save = {
            listOf(
                it.model
                    ?.provider
                    ?.name
                    .orEmpty(),
                it.model?.modelId.orEmpty(),
                it.mode?.name.orEmpty(),
            )
        },
        restore = { saved ->
            val provider = saved[0].takeIf(String::isNotEmpty)?.let(ProviderView::valueOf)
            StartChoice(
                model = provider?.let { DefaultModel(it, saved[1]) },
                mode = saved[2].takeIf(String::isNotEmpty)?.let(SessionMode::valueOf),
            )
        },
    )

/** The pages of Home's menu: the menu itself, then the mode or model sheet it opens. */
private enum class HomeMenuPage { Menu, Mode, Model }

/**
 * Home's 3-dots menu. Its Permission mode and Model rows open the real mode and model sheets, and a
 * pick goes to [onChoice], is saved as the default for new sessions (the project's default on a
 * project's Home, the app default on a chat's), and closes the menu. Bypass is never saved as a
 * default. [projectId] is null for a chat.
 */
@Composable
internal fun HomeMenuHost(
    module: AppModule,
    nav: TetherNav,
    projectId: String?,
    choice: StartChoice,
    onChoice: (StartChoice) -> Unit,
    onDismiss: () -> Unit,
) {
    var page by rememberSaveable { mutableStateOf(HomeMenuPage.Menu) }
    val preview by produceState<SessionStartPreview?>(null, projectId, choice) {
        value = previewOf(module, projectId, choice)
    }
    val mode = preview?.mode ?: SessionMode.ASK
    val settings = settingsDepsOf(LocalContext.current)
    when (page) {
        HomeMenuPage.Menu ->
            HomeMenuSheet(
                title = stringResource(homeMenuTitleRes(projectId == null)),
                mode = mode,
                modelLabel = preview?.modelId.orEmpty(),
                onMode = { page = HomeMenuPage.Mode },
                onModel = { page = HomeMenuPage.Model },
                onDismiss = onDismiss,
            )
        HomeMenuPage.Mode ->
            ModeSheet(
                state = ModeSheetState(current = mode),
                running = false,
                onChoose = { picked ->
                    onChoice(choice.copy(mode = picked))
                    module.closeInBackground {
                        val defaults = settings.projectDefaults
                        rememberPickedMode(settings.store, defaults, projectId, picked)
                    }
                    onDismiss()
                },
                onConfirmBypass = {},
                onCancelBypass = {},
                onDismiss = onDismiss,
                showBypass = false,
                scopeRes = HOME_MODE_SCOPE_RES,
            )
        HomeMenuPage.Model ->
            HomeModelSheet(module, nav, preview, choice, onChoice, onDismiss)
    }
}

/** The real model sheet, fed by [StartModelViewModel] because no session exists yet. */
@Composable
private fun HomeModelSheet(
    module: AppModule,
    nav: TetherNav,
    preview: SessionStartPreview?,
    choice: StartChoice,
    onChoice: (StartChoice) -> Unit,
    onDismiss: () -> Unit,
) {
    val token = remember { System.nanoTime() }
    val current =
        preview?.provider?.let { provider ->
            preview.modelId?.let { DefaultModel(provider, it) }
        }
    val model: StartModelViewModel =
        viewModel(
            key = "home-model-$token",
            factory =
                StartModelViewModel.factory(
                    module.sessionSettings,
                    module.providerGateway,
                    current,
                ) { chosen ->
                    onChoice(choice.copy(model = chosen))
                    onDismiss()
                },
        )
    val state by model.state.collectAsStateWithLifecycle()
    ModelSheet(
        state = state,
        running = false,
        onChoose = model::choose,
        onOpenProviders = {
            onDismiss()
            nav.go(Route.Providers)
        },
        onDismiss = onDismiss,
        onChooseEffort = {},
        onQueryChange = model::onQueryChange,
    )
}

@Suppress("TooGenericExceptionCaught")
private suspend fun previewOf(
    module: AppModule,
    projectId: String?,
    choice: StartChoice,
): SessionStartPreview? =
    withContext(Dispatchers.IO) {
        try {
            module.sessionStarter.preview(projectId, choice)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
    }
