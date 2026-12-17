package app.tether.artifacts

import androidx.compose.ui.graphics.vector.ImageVector
import app.tether.R
import app.tether.design.Presentation
import app.tether.design.TetherIcons
import app.tether.design.TetherInputIcons

/** The name of a format, as the library and the viewer show it. */
internal fun ArtifactFormat.labelRes(): Int =
    when (this) {
        ArtifactFormat.Document -> R.string.artifact_viewer_format_document
        ArtifactFormat.Slides -> R.string.artifact_viewer_format_slides
        ArtifactFormat.WebPage -> R.string.artifact_viewer_format_web_page
        ArtifactFormat.Image -> R.string.artifact_viewer_format_image
        ArtifactFormat.Code -> R.string.artifact_viewer_format_code
        ArtifactFormat.Table -> R.string.artifact_viewer_format_table
    }

/** One line on the format picker that says what the format makes. */
internal fun ArtifactFormat.descriptionRes(): Int =
    when (this) {
        ArtifactFormat.Document -> R.string.artifact_agent_format_document_desc
        ArtifactFormat.Slides -> R.string.artifact_agent_format_slides_desc
        ArtifactFormat.WebPage -> R.string.artifact_agent_format_web_page_desc
        ArtifactFormat.Image -> R.string.artifact_agent_format_image_desc
        ArtifactFormat.Code -> R.string.artifact_agent_format_code_desc
        ArtifactFormat.Table -> R.string.artifact_agent_format_table_desc
    }

/** The icon for a format. Table has no grid icon, so it uses the chart-column icon. */
internal fun ArtifactFormat.icon(): ImageVector =
    when (this) {
        ArtifactFormat.Document -> TetherIcons.FileText
        ArtifactFormat.Slides -> TetherIcons.Presentation
        ArtifactFormat.WebPage -> TetherIcons.Globe
        ArtifactFormat.Image -> TetherInputIcons.Image
        ArtifactFormat.Code -> TetherIcons.Terminal
        ArtifactFormat.Table -> TetherIcons.ChartColumn
    }

/**
 * The words that start the first message, so the model knows the format the person picked. The
 * trailing space separates them from the text the person typed.
 */
internal fun ArtifactFormat.intentRes(): Int =
    when (this) {
        ArtifactFormat.Document -> R.string.artifact_agent_intent_document
        ArtifactFormat.Slides -> R.string.artifact_agent_intent_slides
        ArtifactFormat.WebPage -> R.string.artifact_agent_intent_web_page
        ArtifactFormat.Image -> R.string.artifact_agent_intent_image
        ArtifactFormat.Code -> R.string.artifact_agent_intent_code
        ArtifactFormat.Table -> R.string.artifact_agent_intent_table
    }
