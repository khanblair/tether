package app.tether.readiness

import androidx.lifecycle.ViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** State behind the battery guidance screen. */
data class BatteryGuidanceUiState(
    val guide: OemBatteryGuide,
    val exempt: Boolean,
)

/** Reads the current OEM and battery exemption state. */
class BatteryGuidanceViewModel(
    manufacturer: String,
    brand: String,
    private val source: AndroidBatteryStateSource,
) : ViewModel() {
    private val mutableState =
        MutableStateFlow(
            BatteryGuidanceUiState(oemBatteryGuide(manufacturer, brand), source.isExempt()),
        )

    val state: StateFlow<BatteryGuidanceUiState> = mutableState.asStateFlow()

    /** Re-reads the exemption after returning from system settings. */
    fun refresh() {
        mutableState.value = mutableState.value.copy(exempt = source.isExempt())
    }
}
