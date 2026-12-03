package app.tether.memory

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The install sheet's bounded states. A preview is always held in quarantine until approval. */
enum class SkillInstallPhase { Idle, Loading, Preview, Installing }

@Immutable
data class SkillInstallUiState(
    val phase: SkillInstallPhase = SkillInstallPhase.Idle,
    val url: String = "",
    val preview: SkillInstallPreview? = null,
    val problem: SkillInstallProblem? = null,
    val installedName: String? = null,
)

/** Coordinates preview, explicit approval, and cancellation of one quarantined skill. */
class SkillInstallViewModel(
    private val gateway: SkillsGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(SkillInstallUiState())

    val state: StateFlow<SkillInstallUiState> = mutableState.asStateFlow()

    fun onUrlChange(url: String) = mutableState.update { it.copy(url = url, problem = null) }

    fun previewUrl() {
        val url = state.value.url.trim()
        mutableState.update { it.copy(phase = SkillInstallPhase.Loading, problem = null) }
        viewModelScope.launch {
            callCore(io) { gateway.previewUrl(url) }.fold(
                onSuccess = { preview ->
                    mutableState.update {
                        it.copy(
                            phase = SkillInstallPhase.Preview,
                            preview = preview,
                            problem = null,
                        )
                    }
                },
                onFailure = { failure -> fail(failure) },
            )
        }
    }

    fun previewZip(path: String) {
        mutableState.update { it.copy(phase = SkillInstallPhase.Loading, problem = null) }
        viewModelScope.launch {
            callCore(io) { gateway.previewZip(path) }.fold(
                onSuccess = { preview ->
                    mutableState.update {
                        it.copy(
                            phase = SkillInstallPhase.Preview,
                            preview = preview,
                            problem = null,
                        )
                    }
                },
                onFailure = { failure -> fail(failure) },
            )
        }
    }

    fun approve() {
        val preview = state.value.preview ?: return
        if (!preview.canInstall) return
        mutableState.update { it.copy(phase = SkillInstallPhase.Installing, problem = null) }
        viewModelScope.launch {
            callCore(io) { gateway.approveInstall(preview.id) }.fold(
                onSuccess = { name ->
                    mutableState.update {
                        it.copy(
                            phase = SkillInstallPhase.Idle,
                            preview = null,
                            installedName = name,
                        )
                    }
                },
                onFailure = { failure -> fail(failure) },
            )
        }
    }

    fun cancel() {
        val id = state.value.preview?.id
        viewModelScope.launch {
            if (id != null) callCore(io) { gateway.cancelInstall(id) }
            mutableState.value = SkillInstallUiState()
        }
    }

    fun clearInstalled() = mutableState.update { it.copy(installedName = null) }

    private fun fail(failure: Throwable) {
        val problem = (failure as? SkillInstallFailure)?.problem ?: SkillInstallProblem.Unavailable
        mutableState.update { it.copy(phase = SkillInstallPhase.Idle, problem = problem) }
    }
}
