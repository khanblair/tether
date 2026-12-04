package app.tether.platform

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import app.tether.core.generated.NetworkPlatform
import app.tether.core.generated.SessionRuntime
import java.util.concurrent.CopyOnWriteArraySet

/** Settles a changing boolean after a quiet period. The clock makes this class deterministic. */
class NetworkDebouncer(
    private val settleMs: Long = NETWORK_SETTLE_MS,
    private val emit: (Boolean) -> Unit,
) {
    private var pending: Pending? = null
    private var emitted: Boolean? = null

    /** Records a signal without emitting until [settle] reaches its due time. */
    fun signal(
        online: Boolean,
        nowMs: Long,
    ) {
        pending = Pending(online, nowMs + settleMs)
    }

    /** Emits the last signal after the quiet period, if it changed. */
    fun settle(nowMs: Long) {
        val next = pending ?: return
        if (nowMs < next.dueAtMs) return
        pending = null
        if (emitted != next.online) {
            emitted = next.online
            emit(next.online)
        }
    }

    /** Seeds the current state without waiting for a callback. */
    fun seed(online: Boolean) {
        emitted = online
        pending = null
    }

    private data class Pending(
        val online: Boolean,
        val dueAtMs: Long,
    )
}

/** Reports the validated default network to every live session runtime. */
class NetworkMonitor(
    context: Context,
    private val clock: () -> Long = { android.os.SystemClock.elapsedRealtime() },
) {
    private val manager = context.getSystemService(ConnectivityManager::class.java)
    private val handler = Handler(Looper.getMainLooper())
    private val runtimes = CopyOnWriteArraySet<SessionRuntime>()
    private var started = false
    private var online = false
    private val debouncer =
        NetworkDebouncer { next ->
            online = next
            runtimes.forEach { it.networkChanged(next) }
        }
    private val callback =
        object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = scheduleRead()

            override fun onLost(network: Network) = schedule(false)

            override fun onCapabilitiesChanged(
                network: Network,
                capabilities: NetworkCapabilities,
            ) = schedule(capabilities.isValidated())
        }
    val platform: NetworkPlatform =
        object : NetworkPlatform {
            override fun isOnline(): Boolean = online
        }

    /** Starts monitoring and reports the current validated state before callback changes. */
    fun start() {
        if (started) return
        started = true
        online = readOnline()
        debouncer.seed(online)
        manager?.registerDefaultNetworkCallback(callback)
    }

    /** Stops monitoring and releases its callback. */
    fun stop() {
        if (!started) return
        started = false
        runCatching { manager?.unregisterNetworkCallback(callback) }
        handler.removeCallbacksAndMessages(null)
    }

    /** Adds one runtime to the set woken by a settled network change. */
    fun attach(runtime: SessionRuntime) {
        runtimes += runtime
    }

    /** Removes a runtime when its session connection closes. */
    fun detach(runtime: SessionRuntime) {
        runtimes -= runtime
    }

    internal fun reportForTests(
        online: Boolean,
        nowMs: Long,
    ) {
        debouncer.signal(online, nowMs)
        debouncer.settle(nowMs)
    }

    private fun scheduleRead() = schedule(readOnline())

    private fun schedule(next: Boolean) {
        val now = clock()
        debouncer.signal(next, now)
        handler.postDelayed({ debouncer.settle(clock()) }, NETWORK_SETTLE_MS)
    }

    private fun readOnline(): Boolean =
        manager
            ?.activeNetwork
            ?.let(manager::getNetworkCapabilities)
            ?.isValidated() == true
}

private fun NetworkCapabilities.isValidated(): Boolean =
    hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
        hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)

internal const val NETWORK_SETTLE_MS = 1_000L
