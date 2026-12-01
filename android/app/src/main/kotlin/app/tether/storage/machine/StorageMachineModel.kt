package app.tether.storage.machine

import app.tether.linux.LinuxActivityState
import app.tether.storage.PackStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.withContext

/** True when a shell is open or a process runs in Linux mode, so it must not be removed. */
fun isLinuxRunning(state: LinuxActivityState): Boolean =
    state.shellOpen || state.runningProcesses > 0

/** The packs with the largest size first. */
fun sortedPacks(packs: List<PackStorage>): List<PackStorage> = packs.sortedByDescending { it.bytes }

/** True when some pack has more than one installed version, so pruning would remove something. */
fun hasOldVersions(packs: List<PackStorage>): Boolean =
    packs.groupingBy { it.id }.eachCount().any { it.value > 1 }

/** The failure a storage call reports, or [StorageFailure.Other] for any other error. */
fun failureOf(error: Throwable?): StorageFailure =
    (error as? StorageFailureException)?.failure ?: StorageFailure.Other

/**
 * Runs one storage call on [io]. Cancellation passes through; any other failure becomes a failed
 * [Result], so the view model can show it.
 */
@Suppress("TooGenericExceptionCaught")
internal suspend fun <T> machineCall(
    io: CoroutineDispatcher,
    block: () -> T,
): Result<T> =
    try {
        Result.success(withContext(io) { block() })
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: Exception) {
        Result.failure(failure)
    }
