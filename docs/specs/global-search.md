# Search everything

Status: scoped on 7 Dec 2026 from Blair's answers (task P13-32, on the P13 branch). Nothing here is committed. No GitHub issue or pull request exists until Blair says so.

## 1. Why

Search today only finds chat messages. The drawer's Search button and Home's Search icon open a screen that looks in message text. Each other list (Projects, Sessions, Artifacts, Skills, Vault, Schedules, Files) has its own small in-place filter, and Settings has none. A person who wants "the battery setting", "that web page I made", or "the note about OAuth" has to remember which screen holds it.

Blair wants one search that finds anything in the app. Any item that relates to the words typed must show up.

Blair's decisions, 7 Dec 2026:

| Question | Answer |
|---|---|
| Where does it live? | It replaces the message search. The same Search button opens it. Messages are one result type. |
| What does it find? | Everything: sessions and chats, projects and their files, artifacts, notes, skills, schedules, Settings, About, and the other screens. |
| How deep for Settings? | Every setting row, not only the screens. |
| How do results look? | One grouped list, with a filter menu at the top right. |
| Extra | Recent searches, which can be cleared or reused. |

## 2. Words

- **Result**: one row in the list. It has a group, a title, an optional one-line snippet, an optional small label, and a target that a tap opens.
- **Group**: the kind of result. Each group has a heading and a row in the filter menu.
- **Source**: the code that finds the results of one group.
- **Settings entry**: one row of a settings screen, written in a fixed list inside the app.

## 3. What it finds

A match is the typed words found as a case-insensitive substring of a title or a body, except where the table says otherwise. Matching ignores letter case and keeps accents as typed. A blank query finds nothing and shows recent searches.

| Group | Finds | Match | A tap opens |
|---|---|---|---|
| Sessions | Chat and session titles, the last project name, and message text. Archived sessions are found by title and show an Archived label. | Titles: substring. Messages: the start of a word, through the existing full-text index (typing "batt" finds "battery"). Archived sessions' messages are not searched. | The session. A message hit opens the session at the top (it does not scroll to the message yet). With "This project" picked, a hit on message text has no snippet. |
| Projects | Project names (projects have no description). Archived projects show an Archived label. | Substring. | The project home. |
| Files | File names in every project, and text inside text files (the lines that match, with the line number). | Names: substring. Text: the existing file text search, per project, at most 5 lines per project. | The file viewer at that line. |
| Artifacts | Artifact titles and bodies, old and new, and the format. | The artifact library search (title, description, tags, Text body). | The viewer for an agent-made artifact, the editor for an old one. |
| Notes and skills | Vault note paths and text, memory notes, skill names, descriptions, and text. | Notes: the vault search. Skills: substring on name and description. | The note, or the skill detail. |
| Schedules | Scheduled task names and prompts. | Substring. | The schedule. |
| Settings | Every settings row, every settings screen, About and legal rows, Help and slash commands, MCP servers, connectors, providers, and models. | Substring on the row title, its section, and a short list of extra words (for example "dark" finds Appearance). | The screen that holds the row. |

Limits, stated so nobody is surprised: at most 8 results per group are shown, with a "Show more" row that makes that group the only one (the filter menu choice). Searching file text looks at the 20 most recently used projects, and each source stops after 4 seconds, so a slow source shows "Could not finish" under its heading while the others still show. Message text in archived sessions, the content of binary files, and the content of old Slides, Sheets, Design, and Data artifacts are not searched. A tap on a setting opens its screen and does not scroll to or highlight the row (that can come later).

## 4. The screen

- Reached from the drawer's Search button and Home's Search icon (the route and its `query` and `project` arguments stay the same).
- Top bar: back button, the title "Search", and the filter button (a filter icon with an accent dot while a group is picked or the scope is not the one the screen opened with). Under it a search field (`TetherSearchField`) that takes focus when the screen opens, with a clear button.
- When a project is in view, the filter menu starts with a "Search in" section: "This project" and "All projects". "This project" searches only that project's sessions and files.
- The menu's "Show" section lists All, Sessions, Projects, Files, Artifacts, Notes and skills, Schedules, Settings, each with its result count when above 0. A group with no results is greyed and cannot be picked. The picked row has a check.
- Results are one grouped list: a heading per group in the order of the menu, then its rows. A row has the group icon, the title, one line of snippet with the matched words in bold, and a small label at the end (the project name, Archived, or the screen path such as "Settings > Battery"). The list never reflows while a slower source arrives: a group appears when its source finishes, and a spinner shows beside the heading of a group that is still loading.
- Empty states: before typing, "Recent searches" (section 5), or the hint "Search sessions, files, artifacts, notes, and settings" when there are none. After a search with no result, "Nothing found for 'x'" and a line that says what was searched.
- Search starts 300 ms after the last key. The accent color is not used on this screen except for focus, because nothing here is "your move".

## 5. Recent searches

- A search is saved when the person taps a result or presses search on the keyboard, not on each key. The list keeps 10, newest first, with no duplicates (same words in any letter case move to the top).
- With an empty field the screen shows them under "Recent searches" with a "Clear all" text button. Each row has the clock icon, the words, and an X that removes that one. A tap puts the words in the field and searches at once.
- They are saved in a small file in the app's files folder, so Storage reset and "clear app data" remove them. They are not part of backup.

## 6. The Settings index

A fixed list inside the app, one entry per row that a person can see on a settings screen. An entry has the row's title (the same string resource the row shows), the route of the screen, the section it sits in (also a string resource), and an optional string with extra words. Entries are written by hand, grouped by screen in files under `app/tether/search/index/`.

Rules that keep it honest:
- Entries refer to string resources, never to literal text, so a rename of a row's string renames the entry and a translation follows.
- A unit test fails when a settings route (every `SETTINGS_*_ROUTE`, About, Help, and the skills and memory routes) has no entry.
- Adding or renaming a settings row means adding or editing its entry in the same pull request. `docs/ui-rules.md` says so in the Settings section.

## 7. Order of work

1. The model, the source interface, the matcher, the recent-searches store, and the view model (Kotlin, tested with fakes).
2. The sources, one per group, in parallel. The Settings index is the biggest, so it is split across several people by screen.
3. The screen, with the filter menu, the grouped list, the recent searches, and the route replacing the message search.
4. The core change that lets message search match word starts (a small Rust change in the store).
5. Docs, strings, and registry rows.

## 8. Done when

- Typing a word shows a result from each group that has one, grouped, with the right label, and a tap opens the right screen (session, project home, file at its line, artifact viewer or editor, note, skill, schedule, settings screen).
- Typing "batt" finds a message that says "battery"; typing "dark" finds the Appearance rows; typing the name of an archived session finds it with an Archived label.
- One slow or failing source does not hide the others.
- Recent searches are saved on a tap or Enter, reused with one tap, removed one by one, and cleared; they are gone after a Storage reset.
- The Settings index test fails when a settings route has no entry.
- Tests cover the matcher, the view model (grouping, scope, failure of one source, debounce, recents), each source with a fake gateway, and the index.
