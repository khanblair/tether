package app.tether.memory

import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.SessionRuntimeException

/** The three kinds of agent change that can ask for approval first. */
enum class KnowledgeKind { Skills, Memory, Vault }

/** Whether the agent must ask before it changes skills, memory, or the vault. */
data class KnowledgeSettings(
    val skills: Boolean,
    val memory: Boolean,
    val vault: Boolean,
) {
    /** The same settings with [kind] set to [enabled]. */
    fun with(
        kind: KnowledgeKind,
        enabled: Boolean,
    ): KnowledgeSettings =
        when (kind) {
            KnowledgeKind.Skills -> copy(skills = enabled)
            KnowledgeKind.Memory -> copy(memory = enabled)
            KnowledgeKind.Vault -> copy(vault = enabled)
        }
}

/** Reads and sets the approval switches. Calls block, so run them off the main thread. */
interface KnowledgeSettingsGateway {
    /** The current switch values. */
    fun get(): KnowledgeSettings

    /** Turns the approval switch for [kind] on or off. */
    fun set(
        kind: KnowledgeKind,
        enabled: Boolean,
    )
}

/** The approval switches of the app's shared session runtime, which the agent reads too. */
class CoreKnowledgeSettingsGateway(
    private val lazyRuntime: Lazy<SessionRuntime>,
) : KnowledgeSettingsGateway {
    private val runtime: SessionRuntime by lazyRuntime

    override fun get(): KnowledgeSettings =
        guard {
            KnowledgeSettings(
                skills = runtime.skillWriteApproval(),
                memory = runtime.memoryWriteApproval(),
                vault = runtime.vaultWriteApproval(),
            )
        }

    override fun set(
        kind: KnowledgeKind,
        enabled: Boolean,
    ): Unit =
        guard {
            when (kind) {
                KnowledgeKind.Skills -> runtime.setSkillWriteApproval(enabled)
                KnowledgeKind.Memory -> runtime.setMemoryWriteApproval(enabled)
                KnowledgeKind.Vault -> runtime.setVaultWriteApproval(enabled)
            }
        }

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (failure: SessionRuntimeException) {
            throw AreaFailure(AreaProblem.Unavailable, failure)
        }
}
