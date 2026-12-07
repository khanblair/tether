package app.tether.search

import android.content.Context
import app.tether.R
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactKind
import app.tether.artifacts.labelRes
import app.tether.di.AppModule
import app.tether.nav.mcpServerPath
import app.tether.providers.providerNameRes
import app.tether.search.index.settingsEntries
import app.tether.search.sources.ArtifactSearchSource
import app.tether.search.sources.FileSearchSource
import app.tether.search.sources.HelpSearchSource
import app.tether.search.sources.McpSearchSource
import app.tether.search.sources.ModelSearchSource
import app.tether.search.sources.NoteSearchLabels
import app.tether.search.sources.NoteSearchSource
import app.tether.search.sources.ProjectSearchSource
import app.tether.search.sources.ScheduleSearchSource
import app.tether.search.sources.SessionSearchSource
import app.tether.search.sources.SettingsSearchSource
import app.tether.search.sources.SkillSearchSource
import app.tether.settings.ModelCatalogGateway

/** The file in the files folder that keeps recent searches. */
const val RECENT_SEARCHES_FILE = "recent-searches.txt"

/** Every source the search screen asks, built from the app's gateways. */
internal fun buildSearchSources(
    module: AppModule,
    context: Context,
    models: ModelCatalogGateway,
): List<SearchSource> {
    val lookup = StringLookup { context.getString(it) }
    val settingsTitle = context.getString(R.string.route_settings_title)
    return sessionAndFileSources(module, context) +
        listOf(
            ArtifactSearchSource(
                artifacts = module.artifactGateway,
                bodies = module.textArtifactGateway,
                formatLabel = { format: ArtifactFormat -> context.getString(format.labelRes()) },
                kindLabel = { kind: ArtifactKind -> context.getString(kind.labelRes()) },
            ),
            NoteSearchSource(
                vault = module.memoryArea.vault,
                memory = module.memoryArea.memory,
                labels =
                    NoteSearchLabels(
                        memory = context.getString(R.string.search_notes_label_memory),
                        agentFile = context.getString(R.string.memory_file_memory),
                        userFile = context.getString(R.string.memory_file_user),
                    ),
            ),
            SkillSearchSource(
                skills = module.memoryArea.skills,
                label = context.getString(R.string.search_notes_label_skill),
            ),
            ScheduleSearchSource(
                schedules = module.scheduleGateway,
                offLabel = context.getString(R.string.schedules_off),
            ),
            SettingsSearchSource(
                entries = settingsEntries,
                lookup = lookup,
                path = { section ->
                    if (section == settingsTitle) {
                        section
                    } else {
                        context.getString(R.string.search_settings_path, section)
                    }
                },
            ),
            McpSearchSource(module.mcpGateway, lookup, ::mcpServerPath),
            ModelSearchSource(models, lookup) { context.getString(providerNameRes(it)) },
            HelpSearchSource(module.commandsGateway, lookup),
        )
}

private fun sessionAndFileSources(
    module: AppModule,
    context: Context,
): List<SearchSource> =
    listOf(
        SessionSearchSource(
            projects = module.projectGateway,
            sessions = module.sessionGateway,
            transcripts = module.sessionSettings,
            labels =
                SessionSearchSource.Labels(
                    archived = context.getString(R.string.search_label_archived),
                    chat = context.getString(R.string.search_label_chat),
                    archivedChat = context.getString(R.string.search_label_archived_chat),
                ),
        ),
        ProjectSearchSource(
            storage = module.storageGateway,
            archivedLabel = context.getString(R.string.search_label_archived),
        ),
        FileSearchSource(module.filesGateway, module.projectGateway),
    )
