package app.tether.search.index

import app.tether.search.SettingsEntry

/**
 * Every settings row search can find, from the four index files. The same screen can be listed
 * twice (a link on the Settings home page and the screen's own entry), so a title that appears
 * twice on one route is kept once.
 */
val settingsEntries: List<SettingsEntry> =
    (
        settingsEntriesApp +
            settingsEntriesData +
            settingsEntriesConnect +
            settingsEntriesMore
    ).distinctBy { it.route to it.title }
