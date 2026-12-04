package app.tether.platform

import org.junit.Assert.assertEquals
import org.junit.Test

class NetworkMonitorTest {
    @Test
    fun flappingEmitsOnlyTheSettledValue() {
        val changes = mutableListOf<Boolean>()
        val debouncer = NetworkDebouncer(settleMs = 1_000, emit = changes::add)
        debouncer.seed(true)
        debouncer.signal(false, nowMs = 100)
        debouncer.signal(true, nowMs = 500)
        debouncer.settle(nowMs = 1_499)
        assertEquals(emptyList<Boolean>(), changes)
        debouncer.settle(nowMs = 1_500)
        assertEquals(emptyList<Boolean>(), changes)
        debouncer.signal(false, nowMs = 2_000)
        debouncer.settle(nowMs = 3_000)
        assertEquals(listOf(false), changes)
    }

    @Test
    fun initialSeedDoesNotEmitASecondInitialState() {
        val changes = mutableListOf<Boolean>()
        val debouncer = NetworkDebouncer(emit = changes::add)
        debouncer.seed(false)
        debouncer.signal(false, nowMs = 0)
        debouncer.settle(nowMs = NETWORK_SETTLE_MS)
        assertEquals(emptyList<Boolean>(), changes)
    }
}
