package app.tether.storage.reset

import app.tether.core.KeystoreSecretsPlatform
import app.tether.storage.FakeStorageGateway
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageFreed
import app.tether.storage.StorageGateway
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.KeyStoreException

private const val CORE_BYTES = 100L
private const val CACHE_BYTES = 20L
private const val PREFERENCES_BYTES = 3L
private const val FOREIGN_ALIAS = "_androidx_security_master_key_"

@OptIn(ExperimentalCoroutinesApi::class)
class AppDataResetTest {
    @Test
    fun successRunsEveryStepInOrderAndThenEndsTheProcess() =
        runTest {
            val log = mutableListOf<String>()
            val reset = resetWith(log = log, gateway = ResetGateway(log, failure = null))

            val result = reset.reset()
            assertEquals(
                ResetResult.Done(
                    bytesFreed = CORE_BYTES + CACHE_BYTES + PREFERENCES_BYTES,
                    keystoreCleared = true,
                ),
                result,
            )
            advanceUntilIdle()
            assertEquals(
                listOf("linux", "gateway", "cache", "preferences", "keystore", "exit"),
                log,
            )
        }

    @Test
    fun coreFailureReturnsFailedAndTouchesNothingElse() =
        runTest {
            val log = mutableListOf<String>()
            val reset =
                resetWith(
                    log = log,
                    gateway = ResetGateway(log, failure = StorageFailure.Other),
                )

            assertEquals(ResetResult.Failed(StorageFailure.Other), reset.reset())
            advanceUntilIdle()
            assertEquals(listOf("linux", "gateway"), log)
        }

    @Test
    fun aFailedResetCanBeTriedAgain() =
        runTest {
            val log = mutableListOf<String>()
            var failing = true
            val gateway =
                object : StorageGateway by FakeStorageGateway() {
                    override fun resetAllData(): StorageFreed {
                        log += "gateway"
                        if (failing) throw StorageFailureException(StorageFailure.Other)
                        return StorageFreed(CORE_BYTES, 1L)
                    }
                }
            val reset = resetWith(log = log, gateway = gateway)

            reset.reset()
            failing = false
            assertTrue(reset.reset() is ResetResult.Done)
        }

    @Test
    fun keystoreFailureIsRecordedAndTheProcessStillEnds() =
        runTest {
            val log = mutableListOf<String>()
            val reset =
                resetWith(
                    log = log,
                    gateway = ResetGateway(log, failure = null),
                    keystore =
                        KeystoreCleaner {
                            log += "keystore"
                            false
                        },
                )

            val result = reset.reset()
            assertEquals(false, (result as ResetResult.Done).keystoreCleared)
            advanceUntilIdle()
            assertEquals(log.last(), "exit")
        }

    @Test
    fun exitWaitsForTheShortDelay() =
        runTest {
            val log = mutableListOf<String>()
            val reset = resetWith(log = log, gateway = ResetGateway(log, failure = null))

            reset.reset()
            advanceTimeBy(RESET_EXIT_DELAY_MS - 1)
            assertFalse("exit" in log)
            advanceTimeBy(1)
            runCurrent()
            assertTrue("exit" in log)
        }

    @Test
    fun resetCalledTwiceAtOnceRunsOnce() =
        runTest {
            val log = mutableListOf<String>()
            val reset = resetWith(log = log, gateway = ResetGateway(log, failure = null))

            val first = async { reset.reset() }
            val second = reset.reset()
            val results = listOf(first.await(), second)

            assertEquals(1, results.count { it is ResetResult.Done })
            assertEquals(1, results.count { it == ResetResult.AlreadyRunning })
            assertEquals(1, log.count { it == "gateway" })
        }

    private fun TestScope.resetWith(
        log: MutableList<String>,
        gateway: StorageGateway,
        keystore: KeystoreCleaner =
            KeystoreCleaner {
                log += "keystore"
                true
            },
    ): AppDataReset =
        AppDataReset(
            gateway = gateway,
            cache =
                CacheCleaner {
                    log += "cache"
                    CACHE_BYTES
                },
            preferences =
                PreferencesCleaner {
                    log += "preferences"
                    PREFERENCES_BYTES
                },
            keystore = keystore,
            linux = LinuxStopper { log += "linux" },
            exit = ProcessExit { log += "exit" },
            scope = this,
        )
}

/** A gateway that logs its reset into [log], so the order of the pieces can be checked. */
private class ResetGateway(
    private val log: MutableList<String>,
    private val failure: StorageFailure?,
) : StorageGateway by FakeStorageGateway() {
    override fun resetAllData(): StorageFreed {
        log += "gateway"
        failure?.let { throw StorageFailureException(it) }
        return StorageFreed(CORE_BYTES, 1L)
    }
}

class AppKeystoreCleanerTest {
    @Test
    fun deletesOnlyTheAppAliasAndLeavesOtherEntries() {
        val store =
            FakeKeyEntryStore(
                mutableListOf(KeystoreSecretsPlatform.DEFAULT_ALIAS, FOREIGN_ALIAS, "other"),
            )

        assertTrue(AppKeystoreCleaner(store).delete())
        assertEquals(listOf(KeystoreSecretsPlatform.DEFAULT_ALIAS), store.deleted)
        assertEquals(listOf(FOREIGN_ALIAS, "other"), store.entries)
    }

    @Test
    fun aKeystoreErrorReturnsFalse() {
        val store = FakeKeyEntryStore(mutableListOf(KeystoreSecretsPlatform.DEFAULT_ALIAS))
        store.failure = KeyStoreException("boom")

        assertFalse(AppKeystoreCleaner(store).delete())
    }
}

private class FakeKeyEntryStore(
    val entries: MutableList<String>,
) : KeyEntryStore {
    val deleted = mutableListOf<String>()
    var failure: Exception? = null

    override fun aliases(): List<String> {
        failure?.let { throw it }
        return entries.toList()
    }

    override fun delete(alias: String) {
        failure?.let { throw it }
        entries.remove(alias)
        deleted += alias
    }
}
