package app.tether.nav

import android.net.Uri
import app.tether.search.SearchTarget

/** The route that opens what a search result points at. */
internal fun SearchTarget.routePath(): String =
    when (this) {
        is SearchTarget.Session -> "session/${Uri.encode(sessionId)}"
        is SearchTarget.Project -> projectHomePath(projectId)
        is SearchTarget.File -> fileViewPath(projectId, path, line)
        is SearchTarget.Artifact ->
            if (agentMade) artifactViewPath(artifactId) else "artifacts/${Uri.encode(artifactId)}"
        is SearchTarget.Note -> vaultNotePath(path)
        is SearchTarget.Skill -> skillDetailPath(folder)
        is SearchTarget.Schedule -> schedulePath(scheduleId)
        is SearchTarget.Screen -> route
    }
