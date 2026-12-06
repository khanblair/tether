package app.tether.connectorplatform

import android.content.Context
import androidx.core.content.edit
import app.tether.settings.connectors.ChatConnectorKind

/** The person's choice to run each chat connector, kept in preferences. */
internal object ConnectorSwitch {
    private const val FILE = "connectors"

    fun isOn(
        context: Context,
        kind: ChatConnectorKind,
    ): Boolean = prefs(context).getBoolean(key(kind), false)

    fun set(
        context: Context,
        kind: ChatConnectorKind,
        on: Boolean,
    ) {
        prefs(context).edit { putBoolean(key(kind), on) }
    }

    /** The connectors the person switched on. */
    fun enabled(context: Context): Set<ChatConnectorKind> =
        ChatConnectorKind.entries.filterTo(mutableSetOf()) { isOn(context, it) }

    private fun key(kind: ChatConnectorKind): String = "${kind.name.lowercase()}_service_on"

    private fun prefs(context: Context) = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
}
