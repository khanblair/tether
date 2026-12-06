package app.tether.connectorplatform

import android.content.Context
import app.tether.R
import app.tether.settings.connectors.ChatConnectorKind

/** The chat sentences, read from `strings.xml`. [kind] picks the chat app the sentences name. */
internal class AndroidConnectorTexts(
    private val context: Context,
    private val kind: ChatConnectorKind,
) : ConnectorTexts,
    ConnectorEventTexts {
    override fun via(): String =
        context.getString(
            when (kind) {
                ChatConnectorKind.Telegram -> R.string.connector_via_telegram
                ChatConnectorKind.Discord -> R.string.connector_via_discord
            },
        )

    override fun paired(): String = context.getString(R.string.connector_chat_paired)

    override fun noProjects(): String = context.getString(R.string.connector_chat_no_projects)

    override fun projectList(names: List<String>): String =
        context.getString(
            R.string.connector_chat_projects,
            names.withIndex().joinToString("\n") { (index, name) -> "${index + 1}. $name" },
        )

    override fun noMatch(query: String): String =
        context.getString(R.string.connector_chat_no_match, query)

    override fun started(projectName: String): String =
        context.getString(R.string.connector_chat_started, projectName)

    override fun noKey(): String = context.getString(R.string.connector_chat_no_key)

    override fun noModels(): String = context.getString(R.string.connector_chat_no_models)

    override fun startFailed(): String = context.getString(R.string.connector_chat_start_failed)

    override fun stopped(): String = context.getString(R.string.connector_chat_stopped)

    override fun nothingToStop(): String =
        context.getString(R.string.connector_chat_nothing_to_stop)

    override fun status(snapshot: AppSnapshot): String {
        val titles =
            snapshot.runningTitles
                .take(MAX_STATUS_TITLES)
                .joinToString("") { context.getString(R.string.connector_chat_status_title, it) }
        return context.getString(
            R.string.connector_chat_status,
            snapshot.runningTitles.size,
            titles,
            snapshot.pendingApprovals,
        )
    }

    override fun result(
        end: TurnEnd,
        reason: String?,
    ): String =
        when (end) {
            TurnEnd.Finished -> context.getString(R.string.connector_chat_result_finished)
            TurnEnd.Failed ->
                context.getString(R.string.connector_chat_result_failed, reason.orEmpty())
            TurnEnd.Interrupted -> context.getString(R.string.connector_chat_result_stopped)
        }

    private companion object {
        const val MAX_STATUS_TITLES = 5
    }
}
