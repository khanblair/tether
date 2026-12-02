package app.tether.scheduleplatform

import android.content.Context
import app.tether.home.ProjectGateway
import app.tether.providers.ProviderGateway
import app.tether.session.SessionGateway
import app.tether.session.SessionSettingsGateway
import app.tether.settings.executors.ExecutorsGateway
import app.tether.settings.github.GithubGateway

/** The Android pieces the scheduler needs: app context, store folder, alarms, and the clock. */
class SchedulePlatform(
    val context: Context,
    val root: String,
    val clock: () -> Long = System::currentTimeMillis,
) {
    val alarms = ScheduleAlarms(context)
}

/** The app gateways the scheduler reads for choices, readiness checks, and session history. */
data class ScheduleDependencies(
    val projects: ProjectGateway,
    val providers: ProviderGateway,
    val sessions: SessionSettingsGateway,
    val sessionHistory: SessionGateway,
    val github: GithubGateway,
    val executors: ExecutorsGateway,
)
