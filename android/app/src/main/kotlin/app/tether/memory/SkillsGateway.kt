package app.tether.memory

import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SkillsRuntime
import app.tether.core.generated.SkillsRuntimeException
import java.net.URI

/** One skill folder as the list shows it. An invalid skill has an [error] and no parsed name. */
data class SkillItem(
    val folder: String,
    val name: String,
    val description: String,
    val valid: Boolean,
    val error: String?,
    val enabled: Boolean = true,
)

/** One parsed skill with its body, read only. */
data class SkillDetail(
    val folder: String,
    val name: String,
    val description: String,
    val license: String?,
    val compatibility: String?,
    val allowedTools: String?,
    val metadata: Map<String, String>,
    val body: String,
)

/** One bundled sample skill and whether it is already in the user skills folder. */
data class SampleSkillItem(
    val name: String,
    val description: String,
    val fileCount: Int,
    val installed: Boolean,
)

/** What the skill screens need from the Rust core. Calls block, so run them off the main thread. */
interface SkillsGateway {
    /** Every skill folder, valid or not. */
    fun list(): List<SkillItem>

    /** The parsed skill in [folder]. */
    fun read(folder: String): SkillDetail

    /** The bundled sample skills, with their install state. */
    fun samples(): List<SampleSkillItem>

    /** Copies the sample [name] into the user skills folder. A second install changes nothing. */
    fun installSample(name: String)

    /** The sources and licenses text of the sample skills. */
    fun samplesNotice(): String

    /** Previews a GitHub or direct ZIP link in quarantine without installing it. */
    fun previewUrl(url: String): SkillInstallPreview

    /** Previews pasted SKILL.md text in quarantine without installing it. */
    fun previewText(text: String): SkillInstallPreview

    /** Previews a copied local ZIP in quarantine without installing it. */
    fun previewZip(path: String): SkillInstallPreview

    /** Approves one clean quarantined skill for private user storage. */
    fun approveInstall(id: String): String

    /** Removes one pending quarantine item. */
    fun cancelInstall(id: String)

    /** Persists the enabled state of a skill. */
    fun setEnabled(
        name: String,
        enabled: Boolean,
    )

    /** Runs prune-only skill upkeep and returns the number of archived skills. */
    fun runUpkeep(nowMs: Long): Int
}

/**
 * The real gateway over [SkillsRuntime]. List and read errors use [AreaFailure]; install calls use
 * the typed [SkillInstallFailure] instead.
 */
class CoreSkillsGateway(
    private val lazyRuntime: Lazy<SkillsRuntime>,
    private val sessionRuntime: Lazy<SessionRuntime>? = null,
) : SkillsGateway {
    private val runtime: SkillsRuntime by lazyRuntime

    override fun list(): List<SkillItem> =
        guard {
            val enabledNames =
                sessionRuntime?.let { runtime ->
                    runCatching {
                        runtime.value
                            .commandSheet()
                            .map { it.name }
                            .toSet()
                    }.getOrNull()
                }
            runtime.list().map { view ->
                SkillItem(
                    folder = view.folder,
                    name = view.name,
                    description = view.description,
                    valid = view.valid,
                    error = view.error,
                    enabled = enabledNames?.contains(view.name) ?: true,
                )
            }
        }

    override fun read(folder: String): SkillDetail =
        guard {
            runtime.read(folder).let { view ->
                SkillDetail(
                    folder = view.folder,
                    name = view.name,
                    description = view.description,
                    license = view.license,
                    compatibility = view.compatibility,
                    allowedTools = view.allowedTools,
                    metadata = view.metadata,
                    body = view.body,
                )
            }
        }

    override fun samples(): List<SampleSkillItem> =
        guard {
            runtime.sampleSkills().map { view ->
                SampleSkillItem(
                    name = view.name,
                    description = view.description,
                    fileCount = view.fileCount.toInt(),
                    installed = view.installed,
                )
            }
        }

    override fun installSample(name: String) = guard { runtime.installSampleSkill(name) }

    override fun samplesNotice(): String = guard { runtime.sampleSkillsNotice() }

    override fun previewUrl(url: String): SkillInstallPreview {
        validateUrl(url)
        return installGuard { runtime.skillInstallPreviewUrl(url).toPreview() }
    }

    override fun previewZip(path: String): SkillInstallPreview =
        installGuard { runtime.skillInstallPreviewZip(path).toPreview() }

    override fun previewText(text: String): SkillInstallPreview =
        installGuard { runtime.skillInstallPreviewText(text).toPreview() }

    override fun approveInstall(id: String): String =
        installGuard {
            runtime.approveSkillInstall(id, app.tether.core.generated.SkillScopeView.User).name
        }

    override fun cancelInstall(id: String) = installGuard { runtime.cancelSkillInstall(id) }

    override fun setEnabled(
        name: String,
        enabled: Boolean,
    ) = guard { sessionRuntime?.value?.setSkillEnabled(name, enabled) ?: Unit }

    override fun runUpkeep(nowMs: Long): Int =
        guard { runtime.runSkillUpkeep(nowMs).archivedCount.toInt() }

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (failure: SkillsRuntimeException) {
            throw AreaFailure(failure.problem(), failure)
        }

    private inline fun <T> installGuard(block: () -> T): T =
        try {
            block()
        } catch (failure: SkillsRuntimeException) {
            throw SkillInstallFailure(failure.installProblem(), failure)
        }

    private fun validateUrl(url: String) {
        val uri = runCatching { URI(url) }.getOrNull()
        if (uri == null || uri.scheme != "https" || uri.host.isNullOrBlank()) {
            throw SkillInstallFailure(SkillInstallProblem.BadUrl)
        }
    }
}

private fun app.tether.core.generated.QuarantineView.toPreview(): SkillInstallPreview =
    SkillInstallPreview(
        id = id,
        name = name,
        description = description,
        files = files.map { SkillInstallFile(it.path, it.bytes.toLong(), it.isScript) },
        findings =
            scan.findings.map {
                SkillScanFinding(it.ruleId, it.severity, it.path, it.line.toInt(), it.message)
            },
        canInstall = canInstall,
        sourceLabel = sourceLabel,
    )
