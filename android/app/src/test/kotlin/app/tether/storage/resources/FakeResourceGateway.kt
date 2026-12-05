package app.tether.storage.resources

/**
 * A resource gateway in memory. Set [result] to null to make the read fail. Counts the reads.
 * [onRead] runs inside each read, with the read number, so a test can act mid-read.
 * [maxInFlight] records the most reads that ran at the same time.
 */
class FakeResourceGateway(
    var result: AppResources? = sampleResources(),
) : ResourceGateway {
    var reads = 0
    var maxInFlight = 0
    var onRead: ((Int) -> Unit)? = null
    private var inFlight = 0

    override fun usage(): AppResources {
        reads++
        inFlight++
        maxInFlight = maxOf(maxInFlight, inFlight)
        try {
            onRead?.invoke(reads)
            return result ?: throw ResourceReadException(IllegalStateException("no sample"))
        } finally {
            inFlight--
        }
    }
}

/** A readout with every number set. */
fun sampleResources(): AppResources =
    AppResources(
        rssBytes = 150L * 1024L * 1024L,
        peakRssBytes = 200L * 1024L * 1024L,
        cpuTimeMs = 125_999L,
        threadCount = 42L,
        dataBytes = 3L * 1024L * 1024L * 1024L,
        cacheBytes = 512L * 1024L,
        databaseBytes = 8_192L,
        truncated = false,
    )
