package app.tether.settings

import app.tether.session.SessionMode

/**
 * Remembers a mode picked on Home as the default it stands for, so it holds for the next sessions
 * and after the app restarts. A project's Home saves the project's default, because that default
 * wins over the app default when a session starts. A chat's Home saves the app default. Bypass is
 * never a default, so a Bypass pick saves nothing. Blocking: call it off the main thread.
 */
internal fun rememberPickedMode(
    store: SettingsStore,
    defaults: ProjectDefaultsGateway,
    projectId: String?,
    mode: SessionMode,
) {
    if (mode == SessionMode.BYPASS) return
    if (projectId == null) {
        store.saveDefaultMode(mode)
    } else {
        defaults.save(projectId, defaults.load(projectId).copy(mode = mode))
    }
}
