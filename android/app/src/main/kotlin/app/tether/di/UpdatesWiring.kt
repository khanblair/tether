package app.tether.di

import android.content.Context
import android.os.Build
import app.tether.core.generated.Updater
import app.tether.updates.CoreUpdateGateway
import app.tether.updates.PrefsUpdateStore
import app.tether.updates.UpdatesController
import app.tether.updates.createUpdateInstaller
import app.tether.updates.createUpdatePolicy
import app.tether.updates.isDebuggableBuild
import kotlinx.coroutines.CoroutineScope

/** Builds the update flow shared by the Needs attention list and the About screen. */
internal fun createUpdatesController(
    context: Context,
    scope: CoroutineScope,
): UpdatesController =
    UpdatesController(
        gateway =
            CoreUpdateGateway(
                lazy {
                    // The release has an arm64 APK and a universal one, and the updater picks
                    // by the device's ABIs, so an x86_64 device is not offered an arm64 file.
                    Updater.withAbis(
                        context.cacheDir.resolve("updates").absolutePath,
                        Build.SUPPORTED_ABIS.toList(),
                    )
                },
            ),
        installer = createUpdateInstaller(context),
        policy = createUpdatePolicy(),
        store = PrefsUpdateStore(context),
        currentVersion =
            context.packageManager
                .getPackageInfo(context.packageName, 0)
                .versionName
                .orEmpty(),
        scope = scope,
        isDebuggable = isDebuggableBuild(context),
    )
