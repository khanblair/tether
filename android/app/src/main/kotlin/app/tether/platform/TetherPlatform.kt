package app.tether.platform

import android.content.Context
import app.tether.core.generated.SessionRuntime

/** App-scoped Android callbacks shared by every interactive session runtime. */
class TetherPlatform(
    context: Context,
) {
    val networkMonitor = NetworkMonitor(context)
    val notifyPlatform = ApprovalNotificationPlatform(context)
    val runServicePlatform = AgentRunServicePlatform(context)

    /** Starts the connectivity callback. */
    fun start() = networkMonitor.start()

    /** Stops the connectivity callback. */
    fun stop() = networkMonitor.stop()

    /** Binds all core platform callbacks to one interactive runtime. */
    fun bind(runtime: SessionRuntime) {
        runtime.setNetworkPlatform(networkMonitor.platform)
        runtime.setNotifyPlatform(notifyPlatform)
        runtime.setRunServicePlatform(runServicePlatform)
        networkMonitor.attach(runtime)
    }

    /** Removes a runtime from connectivity updates. */
    fun unbind(runtime: SessionRuntime) = networkMonitor.detach(runtime)

    /** Propagates activity visibility to every live runtime. */
    fun setAppForeground(foreground: Boolean) {
        AgentSessionRegistry.setAppForeground(foreground)
    }
}
