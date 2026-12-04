package app.tether.readiness

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringArrayResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** Explains the battery setting needed for background agent runs. */
@Composable
fun BatteryGuidanceScreen(
    viewModel: BatteryGuidanceViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val launcher =
        BatterySettingsLauncher(
            object : BatteryIntentResolver {
                override fun canResolve(candidate: BatteryIntentCandidate): Boolean =
                    candidate.toIntent().resolveActivity(context.packageManager) != null

                override fun start(candidate: BatteryIntentCandidate) =
                    context.startActivity(candidate.toIntent())
            },
        )
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { viewModel.refresh() }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.battery_title),
                navigationIcon = { BackButton(onBack) },
            )
        },
    ) { padding ->
        Column(
            modifier =
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(padding)
                    .padding(TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(stringResource(R.string.battery_intro), color = TetherTheme.colors.text)
            InlineBanner(
                text =
                    stringResource(
                        if (state.exempt) {
                            R.string.battery_state_exempt
                        } else {
                            R.string.battery_state_needs_action
                        },
                    ),
                tone = if (state.exempt) BannerTone.Success else BannerTone.Warning,
            )
            stringArrayResource(state.guide.kind.stepsRes).forEachIndexed { index, step ->
                Text(
                    text = stringResource(R.string.battery_step, index + 1, step),
                    color = TetherTheme.colors.text2,
                )
            }
            PrimaryButton(
                label = stringResource(R.string.battery_open_settings),
                onClick = { launcher.open(state.guide, context.packageName) },
            )
        }
    }
}

private val OemBatteryKind.stepsRes: Int
    get() =
        when (this) {
            OemBatteryKind.Xiaomi -> R.array.battery_steps_xiaomi
            OemBatteryKind.Huawei -> R.array.battery_steps_huawei
            OemBatteryKind.Oppo -> R.array.battery_steps_oppo
            OemBatteryKind.Vivo -> R.array.battery_steps_vivo
            OemBatteryKind.Samsung -> R.array.battery_steps_samsung
            OemBatteryKind.Transsion -> R.array.battery_steps_transsion
            OemBatteryKind.Generic -> R.array.battery_steps_generic
        }
