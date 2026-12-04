package app.tether.platform

/** The readable text shown by the foreground run notification. */
data class AgentRunNotificationContent(
    val title: String,
    val text: String,
)

/** Builds notification text without depending on Android notification classes. */
fun buildAgentRunNotificationContent(
    sessionTitle: String,
    project: String,
    progress: String?,
): AgentRunNotificationContent {
    val title = sessionTitle
    val projectLine = project
    val text = progress?.takeIf(String::isNotBlank)?.let { "$projectLine · $it" } ?: projectLine
    return AgentRunNotificationContent(title, text)
}
