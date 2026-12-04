package app.tether.memory

import app.tether.core.generated.MemoryRuntime
import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SkillsRuntime
import app.tether.core.generated.VaultRuntime
import java.io.File

/** The gateways of the skills and memory area. The app module creates one set for the app. */
class MemoryAreaGateways(
    val memory: MemoryGateway,
    val skills: SkillsGateway,
    val vault: VaultGateway,
    val knowledge: KnowledgeSettingsGateway,
)

/**
 * Creates the memory, skills, vault, and approval gateways over the app's files folder.
 * [databasePath] is the app database, which the skills runtime reads for project trust.
 * [sessionRuntime] is the app's shared session runtime, which holds the approval switches.
 */
fun createMemoryAreaGateways(
    filesDir: File,
    databasePath: String,
    sessionRuntime: Lazy<SessionRuntime>,
): MemoryAreaGateways =
    MemoryAreaGateways(
        memory = createMemoryGateway(filesDir),
        skills = createSkillsGateway(filesDir, databasePath, sessionRuntime),
        vault = createVaultGateway(filesDir),
        knowledge = CoreKnowledgeSettingsGateway(sessionRuntime),
    )

/**
 * The memory gateway over `<filesDir>/memory`. The folder is created here, not in the screens.
 * The runtime opens on the first call, off the main thread.
 */
fun createMemoryGateway(filesDir: File): MemoryGateway {
    val dir = filesDir.resolve("memory").apply { mkdirs() }.absolutePath
    return CoreMemoryGateway(lazy { MemoryRuntime(dir) })
}

/**
 * The skills gateway over `<filesDir>/skills`. The folder is created here. The runtime gets the
 * app database path, because project-scope skills check project trust there.
 */
fun createSkillsGateway(
    filesDir: File,
    databasePath: String,
    sessionRuntime: Lazy<SessionRuntime>? = null,
): SkillsGateway {
    val dir = filesDir.resolve("skills").apply { mkdirs() }.absolutePath
    return CoreSkillsGateway(lazy { SkillsRuntime.withDatabase(dir, databasePath) }, sessionRuntime)
}

/**
 * The vault gateway over `<filesDir>/memory/vault`, the folder the agent uses. The first call
 * moves any notes left in the old `<filesDir>/vault` folder, then opens the runtime. The lazy
 * block runs on the first call, which is off the main thread, so `onCreate` does not wait.
 */
fun createVaultGateway(filesDir: File): VaultGateway =
    CoreVaultGateway(
        lazy {
            migrateLegacyVault(filesDir)
            val folder = filesDir.resolve("memory").resolve("vault")
            folder.mkdirs()
            VaultRuntime(folder.absolutePath)
        },
    )
