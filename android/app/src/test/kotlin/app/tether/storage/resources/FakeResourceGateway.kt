package app.tether.storage.resources

/** A resource gateway in memory. Set [result] to null to make the read fail. Counts the reads. */
class FakeResourceGateway(
    var result: AppResources? = sampleResources(),
) : ResourceGateway {
    var reads = 0

    override fun usage(): AppResources {
        reads++
        return result ?: throw ResourceReadException(IllegalStateException("no sample"))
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
