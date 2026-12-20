# UI rules

Status: draft 0.1, 18 Nov 2026. Values come from ui-tokens.md; components from ui-registry.md.

## 1. Core rules

1. **The transcript is the product.** Every screen either feeds the transcript (composer, pickers) or explains something in it (diff, files, runs).
2. **The accent means your move.** Only actions the user must take, or is taking, use the accent. The agent's own activity stays neutral. The accent is plum in the light theme and mint in the dark theme (see ui-tokens.md).
3. **Show before doing.** Any action that changes files, runs code, or touches the network shows its exact target before it happens: the path, the command, the URL.
4. **Never hide cost or risk.** Model, mode, context, and cost are always visible in the status line during a session. Bypass shows as the mode name, like every other mode, and adds no banner or color.
5. **One primary action per screen.** Secondary actions go in overflow menus or as text buttons.
6. **Everything by thumb.** Primary actions sit in the bottom half of the screen. Nothing needed often lives only in the top bar.
7. **No gesture-only features.** Every swipe or long press has a visible equivalent.
8. **Familiar words.** Use the same terms as desktop harnesses where the meaning is the same: session, plan mode, accept edits, rewind, compact.

## 2. Layout

Compact (phone portrait), from top to bottom:

```
┌──────────────────────────────┐
│ Top bar: ≡  Project / session  ⋮ │  56 dp
│ Status line: model · mode · ctx · $│  28 dp
│ Pinned checklist (if any)      │  collapsible
│                                │
│ Transcript (scrolls)           │
│                                │
│ Approval bar (when pending)    │  72 dp+
│ Composer                       │  56 dp to 40% height
└──────────────────────────────┘
```

- The navigation drawer (≡) is the only navigation: the destinations, then the pinned and recent sessions, then one bottom row. Edit drawer (in Settings) can hide optional entries, the session lists, and the count of sessions that need you. Home, New chat, Settings, and Edit drawer stay reachable, and so does the Sessions header; hidden destinations still open from direct links. There is no bottom navigation bar; the composer owns the bottom edge.
- The menu button on a top-level screen (Home, Projects, Sessions) shows an accent dot when a session needs the user, and its description says how many ("Open menu. 2 sessions need you."). A newer app version is not a session, so it does not show the dot.

- Back is an arrow icon (`arrow-left`) whose content description is "Back". Never the word "Back" as a text button.
- The navigation icon of a top bar (menu or back) sits so its visible edge lines up with the 16 dp screen padding, the same edge as the titles and rows below it. The icon draws its lines about 4 dp inside its button, so the button moves 4 dp toward the screen edge and keeps its full touch target.
- The system action bar is off. Every screen draws its own top bar.
- Screen padding is `space.4` horizontally. The transcript caps at `layout.transcript-max` wide.
- The keyboard pushes the composer and approval bar up; the transcript stays scrolled to the newest item if it was already at the bottom.
- Sending a message closes the keyboard and takes focus off the field. This holds on Home, in a session, and in the artifact prompt box. Tapping the field brings the keyboard back.
- Every screen, sheet, and the drawer keeps its text fields above the keyboard. A sheet taller than half the screen opens at half height, and a drag up takes it to the full screen. It goes to full height when the keyboard opens, and lifts its content by the keyboard height. A form that can be taller than the space above the keyboard scrolls.

## 3. Rules per view

### Onboarding
- Four screens maximum before the user reaches a project. Each has one primary button and a Skip text button.
- Never ask for unrelated permissions such as notifications or battery during onboarding. A shared
  folder choice can open All files access when the person selects it.
- The workspace step shows the private projects path and a short list of local data paths. Private
  storage is the default. In the `full` flavor on Android 11 and later, Choose a folder opens the shared folder controls.

### Home
- The app opens here, and Home is Chat (decision D81). Top bar: the menu button (with the attention dot), the title "Tether", Search, and a 3-dots menu. The 3-dots menu has two rows, Permission mode and Model, each showing its current value and opening the same sheet as in a session (Bypass is not offered here). A pick is saved as the default for new sessions (a project's Home saves that project's default, a chat's Home saves the app default, the same values as Settings > Permissions), so it holds across sessions and relaunches. The rows start at the defaults from Settings. There is no greeting. The composer sits at the bottom. It is the same composer as in a session: one line with the plus button, the field, voice, and send. The placeholder is "Ask anything" in a chat. Because no session exists yet, the plus button opens only Photo, Camera, and File (File says why it is off); Mention a file and Commands wait for a session. Voice input works.
- Above the composer, one chip. In a chat it reads **Start in a project**. It opens `ProjectPickerSheet`, or New project when there are no projects. The picker's first row is **Chat** (no project; files and web only, no commands), with a check when it is the choice. After a project is picked, the chip names that project, still opens the picker, and an **executor** chip appears next to it. The executor chip names the project's executor and opens Executors settings. It is hidden when the project has no executor saved.
- Send starts a **chat** when no project is chosen, and a project session in the chosen project otherwise. Either way it goes through the same start path as every other way to start a session, opens the real session screen, and sends the typed message and any images there once. The message does not stay in the box. With no provider key, Send is off and the body says why. A chat needs no project.
- The body, top to bottom, each part only when it has content:
  1. **Restore banner**, after a backup restore.
  2. **What is missing.** No provider key: "No provider key yet. Add one to start a session." with **Add a key**.
  3. **Needs you now.** Up to three Needs you items, then the sessions running now. **See all** opens Sessions. A failed session's row ends in a dismiss button instead of a chevron: it hides that failure from Home, the menu dot, and the Sessions Needs you group until the session fails again, and the row still opens the session.
- Home has no Continue row and no card of what a new session loads, so an empty chat is a clean screen. The drawer lists the recent sessions, and a session's menu has **What is loaded**.
- With nothing else to show, the body is one greeting and four suggestions (`StartGreeting`, `docs/specs/greetings.md`). Each suggestion is a full-width tonal row with its text at the start and no outline, so the rows share one width and one left edge with the cards above them. A tap on a row puts its text in the composer and sends nothing. The greeting is about mood, never the time of day, and has the profile name in about half of the lines. It changes from day to day and when the app starts, and holds still in between. A restore banner, the missing key notice, and the Needs you card stay above it.
- An empty list (Sessions, Projects, Scheduled tasks, Skills, Memory, MCP servers, Runs, Usage and cost) shows a greeting of its own kind (`ListGreeting`) in place of the plain "nothing here yet" line, with the screen's hint under it when the hint says what to do. It has no chips, because a list has no composer. A filtered list, a search with no match, and an empty section inside a bigger screen keep their plain text.
- Home has no cards for usage, today, recent projects, or providers. Usage and cost is a drawer destination, providers are in Settings, and projects are in Projects.
- Every build shows only real data, never sample numbers.

### Drawer
- Header: the logo and "Tether", which open Home, and a **pencil** icon at the right edge. The pencil opens a bottom sheet, Edit drawer (`DrawerEditSheet`), with the same switches as Settings, Edit drawer and Restore defaults. A switch changes the drawer behind the sheet at once. The theme choice is not here; it lives in Settings, Appearance.
- Destinations, current one highlighted with `tonal`: **Projects**, **Sessions** (with the count of sessions that need the user when it is not zero), **Runs**, **Usage and cost**, **Artifacts**, **Scheduled tasks**, and **Skills and memory**. Edit drawer can hide the optional ones. Usage and cost and Skills and memory leave the drawer when the Usage screen and the Settings regroup ship (brief steps R6).
- Then a **Pinned** group, which collapses, and the **Sessions** header with one flat list of recent sessions under it, newest first, with the project name and the state as the subtitle ("tether · Needs approval"). Recents show the 8 newest unpinned sessions, then **Show N more**, which opens the list in place to the 20 newest (**Show less** closes it). Once the list is open, "See all sessions" with the count that is left shows below the 20 and opens Sessions. A pin never counts against the 20. Long press renames a session; Sessions has the same action in a visible menu. The **Sessions** header is the one way into the Sessions screen, so the drawer has no separate Sessions row. It ends in a chevron and shows how many sessions need the person when any do (the Count of sessions that need you switch in Edit drawer turns the count off). It stays when Recent sessions is off in Edit drawer, with the lists hidden. While Recent sessions is on and there is no session to list, one line shows under it: "No recent chats or sessions".
- One bottom row, always in the same place: **Settings** (round), **Search** (wide, opens search everything), and **New chat** (round, the accent, opens Home as an empty chat). All three are as tall as a text field (`size.composer-min`), and Search has a field's fill, icon, and text. Edit drawer is also in Settings.
- Choosing a destination clears the screens above Home, so Back from any of them goes Home. The drawer opens by swipe only on Home, Projects, and Sessions. On every screen an open drawer closes when the dimmed area is tapped, when it is swiped away, or with Back.

### Theme choice
- Settings, Appearance holds the choice: System, Light, or Dark. It is saved and applies at once. The drawer has no theme button.

### Project list
- Reached from the drawer. Its top bar has a menu button, the title, and Search.
- Rows show project name, branch, uncommitted change count, last activity. Sort by last activity.
- The primary action is **New project**, which opens a sheet: Clone from GitHub, New empty, Import zip.
- Empty state explains what a project is in one sentence and offers the same three actions.
- A failed clone names its cause: GitHub refused the sign-in (Sign in again), the repository was not found or the account cannot open it, or there is no connection. Any other cause shows the general message. The text never shows a token, a path, or a raw error.
- Search filters the list by project name in place; it does not open another screen.

### Sessions
- Reached from the **Sessions** header in the drawer. Large title, the menu button (with the attention dot), Search, and Filter. The round **New chat** button sits bottom right and opens Home as an empty chat, the same as the drawer's New chat. A chat needs no project, so the button never asks for one.
- Three groups, each only when it has rows: **Needs you** (sessions that wait for approval, then sessions that failed, newest first, then a newer app version, which opens About), **Running**, and **Earlier**. Each row has a status mark, the title, and the project and state. A row has a visible overflow menu: Select, Pin or Unpin, Rename, Archive.
- Filter menu: All, Pinned, Chats, Archived. A chat row shows "Chat" where a project row shows its project name. Archived rows offer Restore. A filter that is not All puts a dot on the Filter button.
- Search turns the top bar into a field in place and filters by title or project. Closing it clears the text.
- Selection: a long press or the Select item starts it. The top bar becomes "N selected" with Pin or Unpin and Archive or Restore for all selected rows. Back or the close button ends it. Delete stays in the session menu, because a batch delete needs a confirmation that names each session.
- Empty: one sentence, and "Start one from Home or from a project." for a new install.
- The old Needs attention route opens this screen. System notifications (approvals in the background, run results) are separate and stay in the Android shade.

### Project home
- Shows repo and branch, uncommitted changes (tap opens the diff), default executor, and the project's sessions: the 5 newest, then **Show N more** and **Show less**.
- Primary action: **New session**. The composer is visible at the bottom so the user can start typing at once.

### New empty project
- A full screen opened from New project > New empty project. One field, **Project name** (1 to 80 characters, no control characters), a line under it ("Stored on this phone, in a private folder."), and a primary **Create** button that stays disabled until the trimmed name is not empty.
- A name that is too long or has a control character shows the reason in `danger` under the field as the user types. Create opens the new project's home. A failure to create the folder shows an inline block with **Try again** and creates nothing.

### Starting a session
- Every way to start a session creates it and opens the real session screen, so there is one composer with its model and mode sheets, slash commands, and mentions. Home starts a **chat**. The drawer's **New chat** opens Home with an empty composer, and no session exists until Send. **New session** on a project home and `/new` in a project session start a **project session**; `/new` in a chat starts another chat. The Sessions screen's New chat button opens Home as an empty chat, like the drawer's. The empty transcript of a new session shows what it loads: the instructions file, memory entries, skills, and the last session. A session left with no message is deleted when its screen closes. Starting a session also reuses an unused empty session in the same place (a chat for a chat, the project for a project session), so two taps never leave two empty rows. When the app starts, it deletes empty sessions older than one minute, which covers a screen that was open when the app was killed.
- **New session** on a project home takes the first provider that has a saved key and the first model in that provider's saved list, creates the session, and opens it. The status line shows the model name. The session opens without tools until approvals ship (P3).
- No provider has a key: no session is created. An inline block says "No provider key yet. Add one to start a session." with **Add a key**, which opens Providers.
- A key is saved but its model list is empty: no session is created. The block says "Test the connection in Providers so the model list is saved." with **Open Providers**.

### Chat
- A chat is a session with no project (decision D81, `docs/specs/chat-and-project-sessions.md`). It works in its own private folder and can write files, search the web, and use memory and skills. It has no shell, Git, CI, MCP, or Linux.
- The session screen reads as a chat: the top bar subtitle is "Chat" with no branch, there is no Review changes action, the plus sheet has no Mention a file row, and the `/` list leaves out diff, commit, push, pr, run, linux, ci, review, doctor, and init. A typed `/run` reads as an unknown command. The empty transcript loads card shows memory and skills only.
- The session menu has **Move to project**, which opens a sheet that lists the projects (most recent first) with the hint that the files are copied into a new folder and that checkpoints made before the move are removed. Picking a project moves the chat, says "Moved to <project>", and reopens the screen as a project session. A busy chat or an archived project shows a banner and the sheet stays open. A chat's menu has no Preview row.

### Session
- The transcript reads like a chat, with no "You" or "Agent" labels: the side says who wrote it (decision D39, which replaces the prototype's inset user message).
- User messages: a bubble aligned to the end, at most 85% of the row, `surface-sunken` background, `radius.lg`, plain text. The accent color is never used for it.
- Agent text: full width, aligned to the start, no background and no bubble, `type.body-m`, with Markdown: bold, italic, strikethrough, inline code, headings (levels 3 to 6 share one style), nested lists, quotes, horizontal rules, pipe tables, and fenced code. Links are tappable: `[text](url)` and bare http or https addresses open in the browser, and a link to this phone (localhost, 0.0.0.0, [::1], or 127.0.0.1) always opens the in-app preview on `http://127.0.0.1` with the same port, path, and query (the preview allows only that origin), which says "The server stopped" when no running session server owns the port. Other schemes and relative paths never open. A table has a soft hairline border and a sunken header row, columns as wide as their content up to 40% of the transcript width, wrapping cells, column alignment from the delimiter row, and sideways scrolling when it is wider than the screen. A link shows its text only.
- Reasoning is one collapsed row, "Thinking" with a chevron, also while the reply streams. Tapping it shows the text. The state is kept per message.
- Under a user bubble: Copy and Edit. Under the last message of each finished agent turn: Copy, and Regenerate on the newest turn only. Edit and Regenerate are off while a turn runs. Edit rewinds the conversation to that message and sends the new text; files are not restored.
- The mode sheet's Bypass confirmation also opens by itself, once, when a session that was in Bypass is opened and Bypass is off (after an app restart). Its title is "Turn Bypass back on?" with a line that says so. The screen lock turns it on, and Cancel clears the reminder and keeps the saved mode.
- Tool calls, diffs, runs, plans, and reports are cards: full width, `surface-sunken` in light mode or `surface` in dark mode, `radius.md`, no border.
- Consecutive read-only tool calls (read, list, glob, grep) group into one collapsed card: "Read 6 files, searched 2 times." Tapping expands the list.
- **Tool details** (Settings, Appearance) sets how much tool activity shows: **Compact** (the default) or **Full**. Every tool has a plain title in both, never its raw name (an unknown tool shows its name with spaces, "web search"). The exact target of a call that runs code, changes something, or uses the network shows while it waits for approval and while it runs, in both modes.
  - Compact merges the agent's own lookups (list or view a skill, read or search notes, search past sessions, list or read a background process, read earlier output) into the read-only group: "Read 2 files, Looked up 3 things." A lookup that failed stays its own card, and a tool that changes something (skill, memory, note writes, skill install) or uses the network (web fetch) never merges.
  - Compact shows a command that finished cleanly as one line, "Ran a command", with its executor and status. A short plain command (`npm test`) keeps showing as itself. A started background server shows its title with the command and keeps its output behind a tap. A command that is waiting for approval, running, failed, timed out, or denied, and a command that exited with a code other than 0, show in full. Tapping the line opens the full command and its output.
  - A run card never prints the core's header lines (executor, reason, exit code, duration) in its output. The badge and the footer show them.
  - Full shows every call as its own card, as before. Reset all on the Appearance screen does not change Tool details.
- While a turn runs, its tool cards sit after the messages, inset by the same 16 dp as a message. When the turn ends, each card the transcript saved moves into its message, so a reply reads after the cards it follows without reopening the session.
- The newest running card shows a running indicator in its header. Nothing else animates.
- A "Jump to latest" button appears whenever the last row is out of view, in any session. It is a round arrow button, and it becomes a pill with the count of new items when rows arrived since the reader scrolled up.
- A running local server appears in a compact bar above the composer. The bar names its port and offers Preview and Stop. It disappears when the process exits or stops, and a close button hides it until a new server or file preview shows up (closing it never stops the server). The bar is 48 dp per line, so the replies above stay readable, and a stale preview line clears when it is opened or the next turn starts. Server preview shows the exact loopback URL in its three-dots menu (under Copy address, with Stop server below it), has no banner, shows the network switch as an icon, keeps other hosts blocked until network is enabled, and never restarts a stopped process.

### Diff view
- Unified diff on compact and medium widths; side-by-side only on expanded and wider.
- File list on top as chips with `+n −m` counts; tapping a chip scrolls to that file.
- Per-hunk **Keep** and **Undo** as text buttons at the hunk's top right. Per-file actions in an overflow menu.
- Quality findings appear inline under the line they refer to, with severity icon and label.
- Line wrapping on by default; toggle in the top bar.

### Files
- Tree view with lazy expansion; ignored files dimmed and hidden by default.
- Viewer is read-only with syntax highlighting. **Ask about this file** inserts an `@` mention into the composer and returns to the session.

### Runs
- Run console shows command (mono), executor badge, live output, exit code, duration.
- **Run elsewhere** offers the other available executors.
- CI runs list shows workflow, branch, status, duration, and a link to the run on GitHub.
- The Runs screen lists the history of the selected project. A local row shows the command (mono) as its title, a line with the status and the time (`Running · 3 min ago`, `Stopped · 21 min ago`, or the exit code and duration), and the session name on one line. The executor badge sits at the end, then one icon button.
- A background command shows a spinner and a **Stop** icon only while its process runs in an open session. When the process is gone (the app was restarted, or the session screen was closed, which ends its processes), the row shows a Stopped mark and no spinner. Stop ends the process and the row updates.
- A local row that is not running shows a **Restart** icon. It opens the session that ran the command with "Run this command again: `<command>`" in the message box. The agent runs it only after you press Send and approve it, like any command. CI rows have no buttons.

### Skills
- Reached from the drawer (Skills and memory, Skills) and from `/skills`. The list shows every skill folder with its description; a skill that cannot be read shows its error.
- **Install** opens the **Add skill** sheet (a GitHub or ZIP link, a picked ZIP file, or pasted SKILL.md text behind **Paste SKILL.md**, each with a quarantine preview). Its first row, **Sample skills**, and the **Browse sample skills** button on an empty list both open the sample gallery: eleven real skills from open repositories (`tdd`, `diagnosing-bugs`, `code-review`, `handoff`, `caveman`, and more), each with an **Install** button. Installing copies the skill into the user skills folder, so it shows in the list and can be run with `/name`. An installed sample shows **Installed**; installing again changes nothing, so edits the user made stay. A **Sources and licenses** row at the end shows where each sample comes from and its license.
- Skills the user or the agent adds later are ordinary user skills: the agent can create, change, and delete them with `skill_manage`, and it writes the standard `SKILL.md` format. The agent can also install one from a GitHub URL or a .zip link with `skill_install`, and in a project session it can write a skill into the project instead (`scope` project). The five bundled skills are not in this list; the agent and the `/` list see them.

### Memory
- Settings, Skills and memory, Memory (also `/memory`). Two tabs for the two files, each a list of entries with a character meter that shows the cap, and add, edit, and remove for entries. A save over the cap, an empty entry, or an entry the scan blocks shows its reason next to the field.
- A read error shows a banner with **Try again**, and tapping the selected tab reads the file again.
- The agent reads these files once when a session starts; a change shows from the next session.

### Vault
- Settings, Skills and memory, Vault (also `/vault`). The Notes tab lists every note, `index.md` and `log.md` first, then the rest by path, with a search field. The app and the agent use the same vault folder, so a note saved here is one the agent can read, and the other way round.
- A note opens as Markdown: headings, lists, emphasis, and code render, a link to an existing note is accent text that opens it, a link to a missing note is plain muted text. Backlinks list under the note. **Edit** replaces the note or adds to the end; `log.md` only offers Add ("The log is append-only."). A note that does not parse opens as raw text so it can be repaired.
- **Map** shows the neighborhood of the index list-style. **Lint** shows three groups: orphan notes, unresolved links (the note and the missing target), and notes that do not parse (each opens in the editor).
- **Export and sync** has three sections: export all notes as one zip, import a zip (existing notes are kept and a changed note is saved beside the old one as a conflict copy), and sync with a folder the user picks (notes are copied both ways, both copies are kept when both sides changed). Each result is shown in words, with the conflicts and with any notes skipped because they look unsafe.

### Skills and memory settings
- Under the Memory, Skills, and Vault rows, an **Agent changes** group has three switches: ask before the agent changes skills, memory, or the vault. Off by default: the agent saves at once and the change shows in the transcript. In Plan mode the agent cannot change memory or the vault whatever the switches say.

### Linux shell
- Full-screen terminal with a key row above the keyboard: Esc, Tab, Ctrl, Alt, arrows, `|`, `/`, `-`, `~`. Ctrl and Alt stay armed for one key, and the next key counts whether it comes from the row or from the Android keyboard (Ctrl then C sends the interrupt).
- The top bar shows the project folder and a network on/off badge.
- The emulator supports shell text, ANSI colours, cursor movement, scrollback, and alternate-screen programs.
- It does not provide mouse reporting, mouse selection, or full terminfo compatibility.
- Long press copies the visible terminal rows. The shell has no horizontal scrolling.

### Search
- One Search screen (`docs/specs/global-search.md`), from the drawer's Search button and Home's Search icon. It finds sessions and chats, projects, files, artifacts, notes, skills, schedules, and settings, grouped under headings, with a filter menu at the top right (the scope when a project is in view, and a group to show). A blank field shows recent searches. The accent color is only for focus.

### Update prompt
- When a newer release is known, a bottom sheet (`UpdateSheet`, built on `TetherSheet`) opens over any screen once per version: the title "Version X is available", the line "You have version Y", a short line that the download runs in the background, the download size, and the release notes drawn as Markdown (`ReleaseNotes`). The one primary button is Update, and the quiet button is Not now, which closes the sheet for that version for good.
- Update starts the download and the sheet closes at once, so the person keeps using the app. The bell dot, the Needs attention item, and About show the update and its progress, and About holds Cancel. A cancelled download goes back to the offer without opening the sheet.
- When the download is verified, the sheet opens again: "Version X is ready to install", with Restart as the primary button and Later as the quiet one. Restart hands the file to the Android installer, which closes Tether while it installs, and the sheet says so. Later hides the sheet for now and saves nothing.
- The other steps follow the update card on About: Open settings when Android must allow installs, and a failure banner with a retry. Failures and installs also open the sheet again.
- The sheet never opens over the lock screen or the first-run flow. The bell dot, the Needs attention item, and About keep showing the update after Not now or Later.
- After the system installer closes Tether and the new version starts, a notice "Tether is updated" on the App updates channel names the version, and a tap opens Tether. It shows only for an update that Tether handed to the installer, and only within 30 minutes of that hand-over.
- Release notes draw headings, lists, bold, italic, code, and links. Links open in the browser (https only). GitHub's shorthand is drawn as links: a pull request or issue URL as `#12`, a compare URL as its range, a commit URL as its short hash, and `@name` as a link to that profile. Blank runs shrink to one blank line, and HTML comments are hidden. Link text is underlined and never the accent color.

### Settings
- Every row a person can see on a settings screen has an entry in the search index (`app/tether/search/index/`). Add or rename a row, and edit its entry in the same pull request. A unit test fails when a settings route has no entry.
- The Notifications screen has the notification permission row, one switch per channel, and a Finished runs section with one switch, Show results in notices (on by default). Off, a finished turn or scheduled task notice shows no result text.
- Grouped list matching product-scope.md F19. The page has labeled sections, in this order: the profile card (no heading); **Models** (Model providers, Models and defaults, Permissions, Budgets); **Tools and agent** (Skills and memory, MCP servers, Executors, Agent readiness, Quality gate, GitHub); **Connections** (Chat connectors); **App** (Appearance, Notifications, Keep Tether running, Edit drawer); **Privacy and data** (Privacy, Storage); and About and updates (no heading). Each section is one list group under its heading, and each row opens its own screen.
- Rows on the main Settings list have a title, a subtitle, and a chevron, and no leading icon. The text names the row, and one row with an icon among rows without looks like a mistake. If a future change adds icons, it adds them to every row.
- Appearance replaces the inline theme control on the main Settings list. It contains the live
  preview, theme, interface size, text size, accent color, custom color picker, reset actions, and Tool details.
- The accent picker is not in the prototype; added by decision D41.
- Storage (the screen that was called Data; route `settings/data`, decision D52) shows, top to bottom: a summary card (the total Tether uses, the free space on the phone, and a stacked bar with a text legend, in neutral tones and never the accent color), The app (app size, data, cache, Open Android app info, Check for updates), then the categories in groups: Your work (Projects, Sessions and history, Memory, vault and skills; badge Your data), Can be rebuilt (Linux mode, Sandbox packs, Caches with Clear caches; badge Can be rebuilt), Rewind data (badge Optional), Private (Keys, size only; badge Contains keys), and Where your data lives (the paths; the projects path opens Workspace folder). Delete all app data is the only item in the Danger zone at the bottom, with a short note under it that says what an uninstall keeps: the backups and zip files you saved, the project folders outside the app, and your keys at providers, GitHub, and MCP servers. When some projects keep their files outside the app (the full build), the Delete all sheet adds a switch, off by default, that also deletes those folders, and it starts off each time the sheet opens. Each folder goes through the same project delete, which refuses a folder that is too broad or has a running session, and the reset stops before the app data is touched if one fails. A folder that is already gone does not stop it. After a failure the sheet says some folders may already be gone.
- A category row is tappable only when it has a detail screen: Projects (size by project, delete), Sessions and history (history retention), Memory, vault and skills (opens Skills and memory), Rewind data (retention, remove unused data), Linux mode (remove the download, the previous version, or Linux mode), and Sandbox packs (remove a pack or old versions). Caches and Keys have no detail screen.
- Every delete on these screens uses one confirmation sheet that names what is deleted and its size, says what stays, and asks for typed text when the loss is permanent (a project, files in a chosen folder, Linux mode, Delete all app data). The confirm button is off while the action runs or is blocked, and Cancel always works.
- Workspace folder shows the effective projects folder and whether it is private or custom. It
  keeps the text field inside the scrolling settings page.
- Destructive actions (delete project, remove Linux mode, clear data) are at the bottom of their group, in `color.danger`, and need confirmation that names the thing being deleted.

### Agent readiness
- Settings, Agent readiness, and `/doctor` open the same screen for the session's project. It shows what the agent can do now: Linux mode (ready, not set up, needs repair), the sandbox packs, the project network switch, git and GitHub (repository and branch, remote, signed in as, identity), the skill count, and the permission mode. A summary line says Ready or how many things need fixing.
- Each problem shows its text, the fix in words, and one button. Linux mode and the network open Executors, GitHub and the identity open the GitHub screen, an unavailable project folder opens Projects, and a missing repository shows the advice only.
- It reads again when it resumes and on pull to refresh. Loading shows skeleton rows, and a failed read shows Try again.

### Questions from the agent
- One card for up to four questions. Each question has an optional short header chip, the question text, and rows with a radio (one answer) or a checkbox (several answers), a label, and a description.
- A question ends with an Other row that opens a text field, unless the agent turned Other off for that question. Submit turns on when every question has an answer. Decide for me skips all of them.
- After the answer the card shows what was chosen and has no controls. Rows are at least 48 dp tall and carry their role for TalkBack.

### Cost
- Summary first in a sentence ("This session: $0.84, 212k tokens"), chart second, data table behind "Show data".
- The Cost screen counts usage, not only spend. The three totals (today, 7 days, 30 days) show the cost and the tokens in and out. Free models cost $0 but their tokens are counted, so the chart and the by-project and by-model tables show them: each table row reads "cost · tokens in, tokens out". When the range has tokens and no spend, the chart shows tokens by day and a line says that free models cost nothing. "No usage yet." appears only when there are no tokens and no spend.

### Artifacts and scheduled tasks

- Artifacts are made by the agent (`docs/specs/agent-artifacts.md`). The Artifacts screen lists them with search and a filter menu at the top right (Show: All, Document, Web page, Image, Code, Table, Editor; Sort by: Recently edited, Title). At the bottom sits a prompt box: a format chip above the real session composer, laid out like Home's start chips. The format can change until the first message is sent; Send starts a chat the way Home does, with the format named in the first message. There is no Create button and no Templates view.
- A successful `artifact_create` or `artifact_update` shows an artifact card in the transcript (format icon, title, "Made" or "Updated", format and version). Tapping it opens the viewer. The viewer also opens by itself once, for the first artifact of a chat.
- The viewer header has the title with a small line under it (the format, then "v2" when the version is not the first, or "v2 of 5" for an old version), the Preview and Source icons, and a menu with Copy, Export, Versions, Reload, Edit, and Open session. Export lists the file types of the format in a sheet: a document gives Markdown, Word, and PDF, a deck gives Markdown, PowerPoint, and PDF, and a table gives CSV and Excel. A web page, a picture, and a code file have one type, so Export opens the save picker at once. The file holds the version on screen. A deck preview centers a title slide (a heading and at most one paragraph) and lists the other slides from the top. The chosen icon sits on a neutral pill, never the accent. The icons are hidden while editing. Reload (in the menu, not shown while editing) shows the newest version and draws the preview again. Changing the model is done in the artifact's session, which Open session reaches, not in the viewer. A web page preview may run script and has no network; a picture never runs script. The person edits the Source text by hand. A save that finds a newer agent version keeps the draft and offers a reload. An old version is read only, with a Restore action.
- Artifacts made before this change (Docs, Slides, Sheets, Design, Data) stay in the list under the Old filter and open in their old editors; export goes through the system picker. A session reply can still be saved from the message menu, which opens a review sheet.
- Scheduled tasks has Yours and Templates views, task editor, detail, and run history. On Yours, the filter menu at the top right holds the filter (All, Enabled, Needs attention, Off) and the sort. Show next run and last result separately. Keep the enable switch distinct from Stop for a running task. Templates begin disabled and show missing capabilities before enable. The permission list in the editor offers Ask before edits, Accept edits, Plan only, and Bypass; a new task starts in Bypass, and the Bypass row says what an unattended run may do. The project is optional for every task, including one copied from a template: the first row of the project sheet is "No project", and the row says the run is a chat. The model row opens the shared model sheet, so it has the same search, provider groups, and badges as Home. A run never appears in Recents, Home, Sessions, a project's list, or search; the run row's Open session button opens it. A run of a Bypass task opens in Bypass in the same app run, with no question; after an app restart the usual screen lock check asks first. The detail screen reads the run history again every 2 seconds while a run is queued or running, so it leaves Running by itself. A failed run's row shows the reason the core gave, such as a model the provider no longer serves.
- At 200% text scale, list rows, forms, and sheets must scroll without hiding controls. Use generated tokens and resource strings; the canvas also has visible actions for moving and resizing elements.

## 4. Key element anatomy

### Tool call card

```
┌──────────────────────────────────────────┐
│ [icon] Verb  target (mono)      status ▾ │  header, 44 dp
├──────────────────────────────────────────┤
│ Output (mono-s, surface-sunken)          │  collapsed to 12 + 12 lines
│ … 140 lines hidden · Show all            │
└──────────────────────────────────────────┘
```

- Verb in past tense when done ("Edited", "Ran"), present progressive while running ("Running"), imperative when awaiting approval ("Run").
- Status: running indicator, check, cross, or pause icon, each with a text label for TalkBack.

### Approval bar

```
┌▌─────────────────────────────────────────┐
│▌ Run in Linux mode                       │  title-s
│▌ npm install && npm test   (mono)        │  exact action, up to 3 lines, expandable
│▌ [Deny]   [Always allow ▾]   [ Allow ]   │  Allow is the accent primary button
└▌─────────────────────────────────────────┘
 ▲ 4 dp accent stripe
```

- Allow sits on the right, under the thumb. Deny is a text button; long-press or its arrow adds a reason.
- "Always allow" opens a menu showing the exact rule that will be created.
- While an approval is pending, the composer stays usable for typing a reply that denies with that reason.
- An agent request to add or change an MCP server is titled "Add an MCP server" or "Change an MCP server" and always shows its exact URL or command in full, never cut in the middle. It asks in every mode and offers no Always allow. When the call needs keys, Allow opens a sheet with the exact target, the line "Your keys are sent to <host>", and one hidden field per key (the `SecretField` component) with where it goes. The typed values stay in the sheet, go to the core only when the person confirms, and the agent never sees them. In Settings, a saved server has an Edit button that opens the same sheet as Add with its saved values: a key field left empty keeps the saved key. The server list has an Import config button that opens a sheet where the person pastes a config and types any key the config only names.
- A server that needs OAuth sign-in shows the status "Needs sign in" (warning tone, key icon) in the list and a sign-in block on its detail screen (`McpSignInRow`). Sign in opens the login page in the system browser and the block shows "Waiting for you to finish in your browser" with Cancel until the browser returns to the app. When the login service does not register apps by itself, `McpClientIdSheet` asks for a client ID and shows the redirect address to register, with Copy. The client secret field is optional, hidden, and never saved by the screen. The agent never starts a sign-in and never asks for a token. When a server it added needs sign in, it tells the person to open Settings, MCP servers, and tap Sign in.
- A git command that uses the GitHub login is titled "Use your GitHub login" and shows the exact command, the working folder, and the GitHub remote on separate lines. It asks in every mode, and the Always allow menu is not offered for it.

### Composer

```
┌──────────────────────────────────────────┐
│ [+]  Message, / for commands               [mic] [send] │
└──────────────────────────────────────────┘
```

One line, in a session and on Home alike, like the Claude app. There are no chips and no dropdowns in the composer.

- Send becomes Stop (square icon) while a turn runs.
- The plus button opens attachments, commands, and file mention. File opens the system picker. A text or code file goes with the message as a fenced block that starts with its name, shown as a removable chip above the field. A file over 100 KB, one that is not UTF-8 text, or a fourth file is refused with a line under the composer.
- Typing `/` lists the built-in commands and then one command for each installed skill, named like the skill (`/tdd`, `/caveman`). Sending `/tdd fix the login bug` sends a message that tells the agent to load that skill and follow it for the text after the name. This works like `/name` in Claude Code and Codex. A skill that is turned off does not appear.
- The mode and the model are changed in the session menu (the three dots in the top bar), in its first group: **Permission mode** and **Model**, each showing its current value and opening its sheet. The status line also opens them when tapped.
- The session menu's second group has **What is loaded** (subtitle "Instructions, memory, and skills"). It opens the Context screen, the same one `/context` opens, and it is the one place that shows what a session loads. The empty transcript of a new session shows no loads card.

### Status line

`Sonnet · Accept edits · 34% · $0.21` in `type.caption`, `text-3`. Tapping any part opens its picker or detail. Bypass is the mode name "Bypass" in the same style as the other modes: no fill, no red text. Blair chose this on 9 Dec, because the confirmation sheet already asks once.

### Diff card

Header: "Edited 3 files  +42 −7". Body: file list with counts. Footer: quality result ("2 warnings" with icon) and **Review** button. Block-level findings show a red label: "1 blocking issue".

### Plan card

Numbered steps, files to touch, commands to run, open questions. Footer: **Run this plan** (primary), **Edit plan**, **Keep planning**.

### Input fields, buttons, and menus

These follow the shapes of a chat app, so a form feels the same on every screen.

- **Composer.** A rounded box with a corner radius of half `size.composer-min`, so one line is a pill like the chips above it and a taller box keeps the same soft corner. It has the sunken fill of the drawer's search pill, no line at rest, and an accent line while it has focus. The plus button, the field, voice, and send share one row in a session and on Home, so an idle composer is one line and grows with the text. The composer has no mode or model chip.
- **Form fields.** `TetherTextField`: the label sits above the field and never moves, the field is a pill with the sunken fill of the drawer's search pill and no line at rest, an accent line shows on focus, and an error shows in the danger color with text under the field. Placeholders show an example of real input. Search fields (`TetherSearchField`) are pills (`radius.full`) with a search icon.
- **Buttons.** The primary button, the secondary button, the danger button, and the outlined test button are pills (`radius.full`). One primary button per screen, at the bottom, full width on a form. A disabled primary button shows why in the text under the field above it. A button that stands alone never shows as bare text:
  - A lone neutral action (Try again, Refresh, Cancel while a task runs, Install, Pair) is a `SecondaryButton`: hairline outline, no fill, full width inside a card or sheet.
  - The one way forward on an empty screen (Browse sample skills, Open providers, New project) is a `PrimaryButton`, centered under the text.
  - The entry point of a destructive action (Delete task, Remove server, Sign out, Disconnect, Stop) is an outlined `DangerButton`, set apart from the content above it. The final confirm in a confirmation sheet or dialog is a solid `DangerButton` (`filled`). The confirm of a dialog that is not destructive is a `PrimaryButton`.
  - A text button (`TetherTextButton`) stays for Cancel, Close, and Not now beside a confirm, for a top bar action, and for a link or action inside a dense row, toolbar, or card header. A destructive text action in a dense row has the danger tone.
- **Long lists.** A list that can run long inside a card, a group, or the drawer shows its first rows and ends in `ShowMoreRow`: **Show N more** while collapsed and **Show less** while open, with a chevron that points the way the list will move. The row is quiet (secondary text, no accent) and at least 48 dp tall, and its open state survives rotation. A list that fits shows no row. A list whose chosen item would be hidden starts open. Where a limit is set: Recents 8 (20 open), Home running sessions 3, a project's sessions 5, each provider's models 6. Scrolling lists such as Sessions and Artifacts do not use it.
- **Chips.** Pills (`radius.full`) with an icon on the left and a caret when they open a choice.
- **Filters and sort.** A list screen never shows a row of filter or sort pills. Its filter and sort choices sit in `TetherFilterMenu`, a filter icon at the top right that opens a popover menu with one section per choice (Show, Sort by, Search in). The icon carries an accent dot while any choice is not its default, and a choice closes the menu. A switch between two different lists (Yours and Templates, Changes and Branches) is a segmented control, not a filter.
- **Menus and choices.** A short list of actions or one choice opens a popover at its button, with the destructive item last. A choice that needs a sentence of explanation, or a form, opens a sheet.
- **Dialogs.** A dialog (`TetherDialog`) is for an interruption that asks for one answer, such as an update that is ready. It has a title, an optional line under it, content that scrolls inside it, one primary button, and a quiet way out. Back and a tap outside close it like the quiet button. It is as wide as the screen minus `space4` on each side, up to `size.dialog-max`, and never taller than `ratio.dialog-max` of the window, so it holds at 200% text. Everything else, including forms and long lists, is a sheet.

## 5. Interactions

| Interaction | Behavior |
|---|---|
| Tap tool card header | Expand or collapse |
| Long-press any message | Menu: Copy, Rewind to here, Edit and resend (user messages only) |
| Swipe a session row left | Archive, with Undo snackbar; also in the row's overflow menu |
| Pull down on the transcript top | Load older messages |
| Type `/` or `@` at word start | Opens command or file sheet above the keyboard |
| Tap status line segment | Opens model picker, mode picker, context breakdown, or cost |
| Back during a running turn | Leaves the screen; the turn keeps running in the service |
| Stop button | Interrupts after the current tool finishes, or at once if streaming text |
| Notification Allow / Deny | Same as the approval bar |
| Hardware keyboard | Enter sends, Shift+Enter new line, Ctrl+K command sheet, Esc interrupts |

Haptics: a light tick on Allow, Deny, and send. No haptics on streaming or automatic events.

Critical flows that must have UI tests (code-standards.md section 7): send and stream, stop, approve, deny with reason, always allow, plan to run, diff hunk keep and undo, rewind each option, model switch mid-session, Bypass on and off.

## 6. Feedback states

| State | Display |
|---|---|
| Loading a list | Skeleton rows matching the real layout; never a full-screen spinner |
| Waiting for first token | "Thinking" label with a running indicator in the transcript, plus elapsed seconds after 5 s |
| Streaming | Text appears in place with a caret at the end |
| Tool running | Card header running indicator; live output for runs |
| Awaiting approval | Approval bar; notification if backgrounded |
| Empty | One sentence of what goes here and one action to fill it |
| Error, retryable | Inline block in `danger-soft` with what happened, what to do, and **Retry** |
| Error, needs settings | Same block with a button to the right settings screen |
| Offline | Banner under the status line: "Offline. The turn will continue when you reconnect." |
| Rate limited | Inline: "Anthropic rate limit. Retrying in 20 s." with **Retry now** |
| Budget reached | Inline block: "Session budget of $2.00 reached." with **Continue** and **Raise budget** |
| Interrupted by system | Block: "Stopped while running `npm test`." with **Resume** and **Discard** |
| Success after action | Snackbar for undoable actions only; otherwise the state change is the feedback |
| Short confirmation | Toast, such as "Copied". No action, gone after 2 s |

A snackbar has an action. It uses the inverse surface: `text` as the background, `bg` as the text, `tonal` for the action. It sits above the bottom edge. A toast has no action. It is a pill on `surface-raised` with a hairline `line-input` border and `text` as the text, so it follows the theme instead of inverting it. It sits at the top, below the status bar. Both follow the app theme (System, Light, Dark), not the device's, sit on `layer.snackbar`, and are announced politely to TalkBack. The app never calls the platform `Toast`, because it ignores the app theme.

## 7. Writing rules

- Follow the writing rules and slop list in project-overview.md.
- Sentence case everywhere.
- Buttons are verbs: "Allow", "Run this plan", "Clone". Never "OK" or "Submit".
- Errors say what happened and what to do: "Key rejected by OpenAI. Check the key in Settings." Never "Something went wrong."
- Name things exactly: the provider, the file, the command, the branch.
- Numbers with units and no false precision: "$0.21", "34%", "12 s".
- No exclamation marks, no emoji, no "Oops".
- Placeholders show an example of real input: "Fix the failing login test".
- Agent-facing system prompt text follows the same rules; the agent's tone in replies is set to be direct and brief.

## 8. Accessibility

- [ ] All text meets the contrast rules in ui-tokens.md section 3.
- [x] Touch targets at least 48 × 48 dp, including chips and hunk buttons. A code pass on 2026-12-05 over every design system component and the shared session, Home, and shell screens found no control under 48 dp.
  Exception: the Copy, Edit, and Regenerate row under a chat message uses 36 dp targets, because the actions are secondary and sit beside each other.
- [ ] Every icon-only control has a content description that names the action.
- [ ] Streaming text is announced politely by TalkBack once per completed paragraph, not per delta.
- [ ] Tool card state changes are announced: "Edit to app.py finished."
- [ ] Approval bar receives TalkBack focus when it appears and announces the action.
- [ ] Diff lines expose "added" or "removed" to TalkBack; `+` and `−` glyphs are always visible.
- [ ] Layouts work at 200% font scale without clipping; the status line wraps to two lines if needed.
- [ ] Reduced motion setting removes all non-essential animation.
- [ ] Full keyboard and switch access, with a visible focus ring.
- [ ] Color is never the only signal: every status has an icon and a label.
- [ ] Headings marked as headings for TalkBack navigation in settings and long cards.

Status on 2026-12-05 (#116). The code pass fixed the top bar title heading, the status line wrap, the loading button name, the drawer header role, and the search pill growth at large font. These stay open until a device run with TalkBack and at 200% font (listed in `docs/progress-tracker.md`):

- Contrast: two pairs are missing from the contrast table in `tokens/tokens.json` (success on success-soft, info on surface-sunken). Info on surface-sunken is 4.18 in the light theme, below the 4.5 needed for text.
- Text fields: the label sits outside the field, so TalkBack may not read a field name. The error text is not an error state yet.
- Color as the only signal: the selected drawer item and the Info and Warning banners rely on color and tone.
- A message press in the transcript offers an empty action to TalkBack. The long press is the real action.
- Chips, menu items, and session titles cut at 200% font.

## 9. Performance

- Transcript uses `LazyColumn` with stable keys and `contentType` per block kind.
- Text deltas update one `AnnotatedString` per block; batching happens in the core (32 ms).
- Code highlighting spans come from the core once per block and are cached.
- Long tool output renders only the visible collapsed lines; "Show all" opens a dedicated viewer for over 2,000 lines.
- Images in the transcript load as thumbnails at display size.
- No shadows or blur on scrolling content.
- Baseline profiles cover app start, opening a session, and scrolling the transcript.

## 10. Responsive layouts

| Width | Session layout | Diff and files |
|---|---|---|
| Compact | Single pane | Full-screen route |
| Medium | Single pane, wider margins | Side sheet from the right, 60% width |
| Expanded | Transcript left, detail right | Detail pane shows diff, file, or run |
| Large | Sessions list, transcript, detail | Same as expanded |

Rotation and foldable posture changes keep the session state and scroll position. In horizontal orientation on a phone, the composer collapses to one line until focused.

<!-- slop-lint:off -->

## 11. Do and don't

| Do | Don't |
|---|---|
| "Edited `src/auth.py`  +12 −3" | "I've made some changes to improve your authentication!" |
| Accent only on Allow, primary buttons, active mode, focus | Accent headers, decorative accent icons |
| Show the full command in the approval bar | "The agent wants to run a command" |
| "Key rejected by Gemini. Check the key in Settings." | "Oops! Something went wrong." |
| Collapse six reads into "Read 6 files" | Six separate cards for six reads |
| Skeleton rows while loading the session list | A centered spinner on an empty screen |
| "Run this plan" | "Let's go!" |
| Text summary above each chart | A chart with no explanation |

## 12. AI slop checklist for visuals and copy

Check every new screen and string against this list before merge.

| Tell | Tether's rule |
|---|---|
| Purple or rainbow gradients | No gradients anywhere |
| Sparkle or magic-wand icons for AI features | Icons name the action (file, terminal, branch) |
| Glass, blur, glowing borders | Flat tonal surfaces only |
| Every card with a border and a shadow | Tone separates; borders only on inputs |
| Oversized rounded corners on everything | Radius scale in ui-tokens.md; cards 12 dp |
| Generic stock illustrations or 3D blobs in empty states | One sentence and one action; no illustration |
| Emoji in headings, buttons, or lists | None |
| Chat bubbles for agent output | Full-width blocks; only user messages are inset |
| "Welcome back!" greetings and cheerful filler | Open on the work: last session and composer |
| Vague buttons ("Get started", "Explore", "Learn more") | Verbs naming the result ("Clone repo", "Add key") |
| Banned words from project-overview.md | `slop-lint` fails the build |
| Fake numbers in mockups or empty states | Real or clearly sample data, labeled as sample |
| Centered everything | Left-aligned text; center only single-line empty states |
| Animated typing effects for non-streamed text | Text appears at once unless it is actually streaming |
| Inconsistent icon styles mixed from several sets | Lucide only |

<!-- slop-lint:on -->
