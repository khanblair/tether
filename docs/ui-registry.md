# UI registry

Status: draft 0.2, 18 Nov 2026. Every UI component in the app, one row each. Check here before building a component; update the row when you build or change one.

## How to read an entry

| Column | Meaning |
|---|---|
| Name | Composable name, PascalCase |
| Purpose | What it is for, in one line |
| Props | Main parameters (state in, lambdas out). `modifier` is implied for all |
| States | Visual states it must render, each covered by a screenshot test |
| Phase | Build plan phase in which it is first needed |
| Status | Planned, In progress, Built, Changed (since last screenshot update), Deprecated |

All components start as **Planned**. Screenshot tests start with the first feature screens (P1). Until then, **Built** means the component exists and was checked by hand in the light and dark themes.

## Where components live

- Shared components: `android/designsystem/src/main/kotlin/app/tether/design/components/`
- Feature-only components: `android/feature-*/.../components/`
- A feature component used by a second feature moves to `designsystem` and its row moves to the matching group here.
- Screenshot tests: same module, `src/test/kotlin/.../screenshots/`, one test per state listed.

## Foundations

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `ArtifactLibraryScreen` | List and manage artifacts, filter by format and sort in the top-right filter menu, and start an artifact chat from a prompt box | `gateway`, open/back callbacks, `onStartArtifact` | empty, loading, error, list, filtered | P13-31 | Built |
| `ArtifactPromptBox` | The format chip above the real session composer. The format is changeable until a message is sent | `format`, `onFormatChange`, `onStart` | each format, message given back | P13-31 | Built |
| `ArtifactFormatSheet` | Picks the format of the artifact to make | `selected`, `onSelect` | each format selected | P13-31 | Built |
| `ArtifactViewerScreen` | Shows one agent-made artifact. The header has the format and version as a small line, Preview and Source icons, and a menu (Copy, Export, Versions, Reload, Edit, Open session); hand edit, copy, export, and versions | `state`, `handlers`, `renderer` | loading, failed, preview, source, editing, conflict, new version, old version | P13-31 | Built |
| `ViewerExportSheet` | The file types an artifact exports as, one row each with the extension under the name. It is skipped when the format has one type. App module | `choices`, `onChoose`, `onDismiss` | default | P13-37 | Built |
| `ArtifactVersionsSheet` | Lists the saved versions with author, time, and note | `versions`, `shownVersion`, `onPick` | loading, list | P13-31 | Built |
| `ArtifactCard` | The transcript card for a made or updated artifact | `result`, `updated` | made, updated, no title | P13-31 | Built |
| `ArtifactEditorScreen` | Hosts the five editors, save status, source links, and export | `gateway`, `artifactId`, navigation | loaded, dirty, conflict, export failure | N2-03 | In progress |
| `SessionArtifactProposalSheet` | Review a session reply before creating an artifact | reply, source IDs, confirm/dismiss | draft, saving, failure | N2-03 | In progress |
| `ScheduleLibraryScreen` | Search tasks and templates; filter and sort tasks in the top-right filter menu | `gateway`, navigation | empty, loading, error, list, templates | N2-02 | In progress |
| `ScheduleEditorScreen` | Edit recurrence, time zone, model, permissions, and budget | task or template, save/back | draft, validation, saving | N2-02 | In progress |
| `ScheduleDetailScreen` | Enable, run, stop, and inspect history | task ID, actions | disabled, running, blocked, failed, completed | N2-02 | In progress |
| `DrawerSettingsScreen` | Toggle optional drawer entries and restore defaults | preferences, save/reset | default, customized | N2-04 | In progress |
| `DrawerEditSheet` | The bottom sheet the drawer's pencil opens: the same switches and Restore defaults as `DrawerSettingsScreen`, from one shared list. The switches scroll inside the sheet. App module | `preferences`, `onDismiss` | default, customized | P13 | Built |


| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `TetherTheme` | Applies tokens, color scheme, typography. Material dynamic color is off | `mode` (`ThemeMode`: System, Light, Dark) | light, dark, system | P0 | Built |
| `TetherSurface` | Tonal surface wrapper | `tone` (bg, surface, sunken, raised), `elevation` | each tone × light, dark | P0 | Planned |
| `TetherText` | Text bound to type tokens | `text`, `style` token, `color` token, `maxLines` | default, truncated | P0 | Planned |
| `MonoText` | Inline code, paths, commands | `text`, `size` (mono, mono-s, mono-label) | default, truncated middle for paths | P0 | Planned |
| `TetherIcon` | Lucide icon with token sizing; the icons live in `TetherIcons`: circle-check, circle-x, circle-dot, circle-pause, chevron-left, chevron-right, zap, trash-2, eye, eye-off, key-round, menu, search, bell, settings, folder, folder-open, git-branch, package, plus, brain, loader, x, arrow-left, house, sun, moon, monitor, chart-column, activity, chevron-down, pin, pin-off, square-pen, list-filter, check | `icon`, `contentDescription`, `tint`, `size` | default, tinted | P0 | Built |
| `FocusRing` | Keyboard focus indicator modifier | `shape` | unfocused, focused | P0 | Planned |

## Buttons and inputs

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `PrimaryButton` | The one accent action per screen, a pill | `label`, `onClick`, `enabled`, `loading` | enabled, pressed, disabled, loading, focused | P0 | Built |
| `SecondaryButton` | Neutral outlined pill for a lone action (Try again, Cancel while a task runs, Refresh, Install, Browse sample skills when it is not the way forward). Hairline border, no fill, at least 48 dp tall. Full width in a card or sheet | `label`, `onClick`, `modifier`, `icon`, `enabled` | enabled, pressed, disabled, focused | P13 | Built |
| `DangerButton` | Pill for a destructive action. Outlined in the danger color for the entry point (Delete task, Remove server, Sign out, Stop); `filled` makes it a solid danger pill, used only for the final confirm in a confirmation sheet or dialog | `label`, `onClick`, `modifier`, `icon`, `enabled`, `filled` | outlined, filled, pressed, disabled | P13 | Built |
| `ShowMoreRow` | The last row of a list that shows only its first rows: "Show N more" while collapsed, "Show less" while open, with a chevron. Quiet text, at least 48 dp tall. The caller words the label (`showMoreLabel` in the app module) and keeps the open state. `limitedTo` and `hiddenBeyond` cut the list and count what is hidden | `label`, `expanded`, `onClick` | collapsed, expanded | P13 | Built |
| `TetherTextButton` | Low-emphasis action | `label`, `onClick`, `tone` (`TextButtonTone`: neutral, danger), `icon`, `enabled` | enabled, disabled, danger | P0 | Built |
| `TetherIconButton` | Icon-only action, 48 dp target | `icon`, `contentDescription`, `onClick`, `enabled`, `tint` | enabled, pressed, disabled | P1 | Built |
| `TetherSearchField` | Single-line search pill with a leading icon and a clear button | `value`, `onValueChange`, `placeholder`, `clearLabel` | empty, filled, focused | P1 | Built |
| `TetherTextField` | The form text field. The label sits above the field and does not move. A pill with a sunken fill and no line at rest; an accent line shows on focus, and an error shows in the danger color with text. Supports a placeholder, leading and trailing icons, supporting text, keyboard options, and several lines | `value`, `onValueChange`, `label`, `placeholder`, `supportingText`, `isError`, `singleLine`, `minLines`, `maxLines`, `enabled`, `keyboardOptions` | empty, filled, focused, error, disabled, multi-line | P13 | Built |
| `SecretField` | Masked key input with paste and reveal. Reveal asks the caller for a biometric check | `value`, `onValueChange`, `label`, `revealed`, `onToggleReveal`, `onPaste`, `hint`, `error` | empty, masked, revealed, error | P1 | Built |
| `ToggleRow` | Setting with a switch | `title`, `description`, `checked`, `onCheckedChange` | on, off, disabled | P1 | Planned |
| `SelectRow` | Setting that opens a picker | `title`, `value`, `onClick` | default, disabled | P1 | Planned |
| `SegmentedControl` | Two to four exclusive options | `options`, `selected`, `onSelect`, `label` | each selected, disabled | P1 | Built |
| `Chip` | Compact selectable label | `label`, `icon`, `selected`, `onClick` | default, selected, disabled | P1 | Planned |

## Navigation and structure

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `TetherTopBar` | Top app bar. The title and the subtitle each take one line and end in an ellipsis | `title`, `subtitle`, `navigationIcon`, `actions` | default, with subtitle, long title | P0 | Built |
| `HomeDrawer` | The drawer: the header (logo and name, which open Home, and a pencil that opens `DrawerEditSheet`), destinations (Projects, Runs, Usage and cost, Artifacts, Scheduled tasks, Skills and memory), a collapsing Pinned group, the Sessions header (the one way into the Sessions screen, with a chevron and the attention count, and it stays when the lists are hidden) over one flat list of recent sessions with the project and state as the subtitle ("No recent chats or sessions" when there are none), "See all sessions" with the count that is left, and `DrawerFooter`. Lives in the app module | `sessions`, `currentRoute`, `attentionCount`, `visibility`, `now`, `links` (`DrawerLinks`), `actions` (`DrawerSessionActions`), `preferences` | with pinned and recent sessions, no sessions (empty line), each destination selected, the Sessions header with the attention count, lists hidden | P13 | Built |
| `DrawerItem` | Drawer destination row; the current one is `tonal` | `label`, `icon`, `selected`, `onClick`, `badge` | default, selected, pressed, with badge | P1 | Built |
| `DrawerFooter` | The drawer's bottom row: Settings (round), Search (wide), New chat (round, the accent). Lives in the app module | `onOpenSettings`, `onOpenSearch`, `onNewSession` | default | P13 | Built |
| `NotificationBell` | Bell in the top bar; an accent dot when something needs the user | `hasAttention`, `contentDescription`, `onClick` | quiet, attention | P1 | Built |
| `AttentionIconButton` | Icon button that can carry the accent attention dot. It is the menu button on a top-level screen, so a session that waits for the user shows on every such screen. The dot is decorative; the content description carries the count. `NotificationBell` is built on it | `icon`, `hasAttention`, `contentDescription`, `onClick` | quiet, attention | P13 | Built |
| `TetherLargeTitleBar` | Header of a list or settings screen: the buttons in one row, then the title on its own line, so the title is never cut short beside the buttons. The title is a heading for TalkBack | `title`, `navigationIcon`, `actions` | menu button, back button, with actions | P13 | Built |
| `SelectionTopBar` | Top bar of selection mode: a close button, the "N selected" title, and the batch actions | `title`, `closeDescription`, `onClose`, `actions` | one selected, many selected | P13 | Built |
| `TetherPopoverMenu` | Small menu that opens at the button that owns it, for a short list of actions or one choice. Holds `TetherPopoverItem` rows and `TetherPopoverDivider`. A form or a choice that needs an explanation uses a sheet instead | `expanded`, `onDismiss`, `content` | closed, open | P13 | Built |
| `TetherPopoverItem` | One row of a popover: label, optional icon, danger tone, a check when selected, and a supporting line that gives the reason a row is off. Destructive rows come last, after a divider | `label`, `onClick`, `icon`, `enabled`, `danger`, `selected`, `supportingText` | default, selected, disabled with reason, danger | P13 | Built |
| `TetherFilterMenu` | The filter button of a list screen, at the top right: a filter icon with an accent dot while a choice is not its default, opening a popover menu with one titled section per `FilterGroup` and a check on the picked `FilterOption`. It replaces rows of filter and sort chips. Design system | `contentDescription`, `active`, `groups` | closed, open, active dot, a greyed option | N2-02 | Built |
| `TetherCreateButton` | The one round create button of a list screen, bottom right. The content description names what it creates. The composer's plus means "add to message", so a create button uses a specific icon where one exists | `contentDescription`, `onClick`, `icon` | default, pressed | P13 | Built |
| `SectionTitle` | Small heading above a list group | `text` | default | P1 | Built |
| `ListGroup` | Bordered container for stacked rows | `content` | default | P1 | Built |
| `ProjectRow` | Project: folder icon, name, branch (the line is left out when the branch is blank, as for a folder that is not a Git repository), summary, optional badge | `name`, `branch`, `summary`, `onClick`, `badge` | default, pressed, with badge | P1 | Built |
| `ProjectPickerSheet` | Modal project list with last activity and a check on the selected project. With `showChat` it adds a first row, Chat (no project), selected when `selectedId` is null | `projects`, `selectedId`, `onSelect`, `onDismiss`, `showChat`, `onSelectChat` | list, selected row, empty, Chat row | P1 | Built |
| `MarkdownTableView` | A pipe table from an agent reply: a sunken header row, hairline borders in the soft line color, content-sized columns capped at 40% of the transcript width, wrapping cells, per-column alignment, sideways scroll when wider than the screen. App module | `table`, `styles` | header only, many rows, wide table, aligned columns, empty cells, streaming partial row | P1 | Built |
| `SessionRow` | Session: status mark, title, subtitle | `title`, `subtitle`, `state` (`SessionState`), `onClick` | each state | P1 | Built |
| `SessionsScreen` | The Sessions list: large title with the menu button and its attention dot, Search in place, a Filter menu (All, Pinned, Archived), the groups Needs you, Running, and Earlier, selection mode with batch Pin and Archive, and the round New chat button, which opens Home as an empty chat. Lives in the app module | `state` (`SessionsUiState`), `attentionCount`, `model` (`SessionsViewModel`), `handlers` (`SessionsHandlers`) | loading, groups, empty, empty with a filter, search, selecting, failure banner | P13 | Built |
| `SessionListRow` | A Sessions row: status mark, title, and the project and state. A visible overflow menu holds Select, Pin or Unpin, Rename, and Archive or Restore, so a long press is never the only way. In selection mode it shows a checkbox. App module | `session`, `now`, `selecting`, `selected`, `archived`, `actions` (`SessionRowActions`) | each state, pinned, selecting, archived | P13 | Built |
| `ListRow` | Generic row: icon, title, subtitle, trailing | `title`, `subtitle`, `leading`, `trailing`, `onClick`, `enabled`, `danger` | default, pressed, disabled, danger | P1 | Built |
| `TetherSheet` | Modal bottom sheet with a title. A sheet taller than half the screen opens at half height and drags up to full height; a shorter one wraps its content. It goes to full height when the keyboard opens, and its content rises above the keyboard | `title`, `onDismiss`, `content` | default | P1 | Built |
| `ModelSheet` | Pick the session's model (also the next session's on Home, and a scheduled task's in the schedule editor) from the saved lists of providers with a key, with a search field (every word must appear in the name or id) above the list and the thinking effort below it. App module | `state`, `running`, `onQueryChange`, `onChoose`, `onOpenProviders`, `onDismiss` | list, empty, no match, disabled while a turn runs | P1 | Built |
| `ModeSheet` | Pick one of five permission modes; Bypass asks for the screen lock, or a plain confirmation on a phone with none. It opens on the Bypass confirmation ("Turn Bypass back on?") when a session that was in Bypass is opened after an app restart. App module | `state`, `running`, `onChoose`, `onConfirmBypass`, `onCancelBypass`, `onDismiss` | each mode selected, bypass confirm, bypass remembered, disabled while a turn runs | P1 | Built |
| `HomeMenuSheet` | Home's 3-dots menu: Permission mode and Model rows (`SessionSettingsRows`) and a hint that the pick is for the next session. The rows open the real `ModeSheet` (without Bypass) and `ModelSheet`, the latter fed by `StartModelViewModel` because no session exists yet. App module | `title`, `mode`, `modelLabel`, `onMode`, `onModel`, `onDismiss` | default | P13 | Built |
| `SessionMenuSheet` | Session menu. First group: Permission mode and Model, each showing its current value and opening its sheet. Second group: Rename, Export as Markdown, Checkpoints (with the edit batch count), What is loaded (opens the Context screen), Archive, and Delete this session in the danger color. Archive and Delete are off with a reason while a turn runs. For a chat (`isChat`) the first group also has Move to project, and the Preview row is hidden. App module | `state`, `running`, `mode`, `modelLabel`, `isChat`, `onMode`, `onModel`, `onMoveToProject`, `onRename`, `onExport`, `onCheckpoints`, `onLoaded`, `onArchive`, `onDelete`, `onDismiss` | default, running, failed | P1 | Built |
| `MoveToProjectSheet` | Sheet that moves a chat into a project: a hint, then the projects most recent first, a spinner while the move runs, and a danger banner when it is refused (busy, project archived to a file, or failed). App module | `state` (`MoveToProjectState`), `onMove`, `onDismiss` | loading, list, empty, moving, busy, archived project, failed | P13 | Built |
| `SessionDeleteSheet` | Confirmation that names the session before it is deleted for good. App module | `state`, `onConfirm`, `onDismiss` | loading, ready, failed | P1 | Built |
| `RewindSheet` | Checkpoints with three restore scopes and a confirmation for file scopes. App module | `checkpoints`, `scope`, `onRewind` | list, empty, confirm, error | P2 | Built |
| `FilesScreen` | Lazy file tree with name and text search and an ignored-files toggle. App module | `viewModel`, `onOpenFile` | loading, tree, empty folder, folder error, truncated listing, ignored shown | P2 | Built |
| `FileViewScreen` | Read-only file text with line numbers, horizontal scroll, and Copy path. App module | `viewModel`, `path` | text, truncated, binary, error | P2 | Built |
| `TurnFooter` | The blocks under the transcript: rejected key, rate limit, other failure, stopped, and the thinking label. App module | `turn`, `providerName`, `onRetry`, `onOpenProviders`, `onDismissStopped` | each problem, stopped, thinking | P1 | Built |
| `MessageActionsSheet` | Long press on a message opens it; Copy only. The visible action row is the main path. App module | `onCopy` | default | P1 | Built |
| `OfflineBanner` | Banner under the status line while the phone has no network. App module. Code name: `NetworkBanner` | none | hidden, visible | P1 | Built |
| `GlobalSearchScreen` | Search everything: the field, a filter menu at the top right (the scope when a project is in view, and a group to show, with counts), one grouped list of results with the match in bold, recent searches on a blank field. Replaces the message search. App module | `viewModel`, `hasProject`, `onBack`, `onOpen` | blank with recents, blank with none, loading per group, results, a failed group, nothing found | P13 | In progress |
| `ImportProjectScreen` | Import a project ZIP: pick a file, name the project, import | `state`, `onChooseFile`, `onNameChange`, `onImport`, `onCancel`, `onImported` | idle, picked, importing, done, failed, name too long, too large | P2 | Built |
| `ExportProjectSheet` | Export a project as a ZIP, with an option to include ignored files | `state`, `onIncludeIgnoredChange`, `onChooseDestination`, `onTryAgain`, `onExported`, `onDismiss` | editing, exporting, failed | P2 | Built |
| `GreetingBlock` | The body of an empty screen: one centered greeting, an optional hint under it, and suggestions as full-width tonal rows with the text at the start. A tap on a row calls `onSuggestion` with its text. No rows and no hint when none are given. `sidePadding` is the block's own side padding; a screen that already pads its content passes zero, as Home does. No state. Design system | `greeting`, `body`, `suggestions`, `onSuggestion` | one line, with a hint, four chips, wrapped chips | P13 | Built |
| `ListGreeting` | The greeting for an empty list of one kind (sessions, projects, tasks, knowledge, tools, runs, usage), with the screen's own hint under it and no chips. Replaces the plain empty text. App module | `kind`, `body` | with a hint, without, with and without a name | P13 | Built |
| `StartGreeting` | The greeting for a kind of start screen (Chat, Project, Artifacts): picks a line from `GreetingSource` and the strings, then draws `GreetingBlock`. Used by Home, the empty session screen, and the Artifacts screen. App module | `kind`, `onSuggestion` | no name, with a name, each kind | P13 | Built |
| `TetherDialog` | Modal dialog for one decision: title, optional subtitle, scrolling content, one primary button, one quiet button. Design system. Built on `Dialog`, `surface-raised`, `elevation.3`, `radius.lg`, `size.dialog-max`, `ratio.dialog-max` | `title`, `onDismiss`, `subtitle`, `confirm` (`DialogAction`), `dismiss` (`DialogAction`), `dismissOnTapOutside`, `content` | with and without each button, content taller than the dialog, 200% text | P13 | Built. Destructive storage actions use `ConfirmDestructiveSheet` instead |
| `UpdateSheet` | The update sheet, built on `TetherSheet`: version, current version, size, notes, and the next step. The offer starts a background download and the sheet steps aside; it opens again with Restart and Later. Shown by `UpdatePromptHost` in `TetherNavHost`. App module | `state`, `onAction`, `onDismiss` | available, downloading (hideable), ready (Restart, Later), needs permission, installing, failed | P13 | Built |
| `ReleaseNotes` | A release's notes as Markdown in a sunken box, with GitHub shorthand drawn as links. Used by the update sheet and by About. App module | `notes`, `modifier`, `maxHeight` | with and without a height limit, empty notes draw nothing | P13 | Built |
| `TwoPaneScaffold` | Expanded and large layouts | `primary`, `detail`, `list` | compact, medium, expanded, large | P10 | Planned |

## Transcript

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `Transcript` | Lazy persisted message list with prose and fenced code. Code name: `TranscriptScreen` | `connection`, `sheets`, `onBack` | empty, load failure, long history | P1 | Built; frame timing unverified |
| `UserMessage` | User's message, inset | `text`, `attachments`, `onLongPress` | default, with images, rewound (dimmed) | P1 | Planned |
| `AgentText` | Streamed Markdown text from the agent | `blocks` (parsed in core), `streaming` | complete, streaming with caret | P1 | Planned |
| `CodeBlock` | Highlighted code with copy | `code`, `language`, `spans` | default, long (scrolls), copied | P1 | Planned |
| `ThinkingBlock` | The reasoning of one message as one collapsed row (brain icon, "Thinking" or "Thinking…" while it streams, chevron); tapping shows the text. State is kept per message. App module | `stateKey`, `text`, `live`, `startOpen` | collapsed, expanded, streaming | P1 | Built |
| `UserBubble` | The user's message as a bubble on the end side, at most 85% of the row, with Copy and Edit below it. App module | `message`, `onEdit`, `onCopy`, `onLongPress` | short, long, no text | P1 | Built |
| `MessageActionRow` | Icon row under a message: Copy, Edit, Regenerate. 16 dp icons in 36 dp buttons, 4 dp apart. App module | `onCopy`, `onEdit`, `onRegenerate` | user, agent, newest turn | P1 | Built |
| `EditMessageSheet` | Sheet with the message text and Send; replies after the message are removed and files stay as they are. App module | `text`, `onSend`, `onDismiss` | default, blank, unchanged | P1 | Built |
| `ToolCallCard` | One tool call with status and output | `call: ToolCallUi`, `expanded`, `onToggle`, `onRunElsewhere` | proposed, awaiting approval, running, succeeded, failed, timed out, denied, blocked | P2 | Built |
| `ToolGroupCard` | Collapsed group of read-only calls; in Compact tool details it also holds the agent's lookups ("Looked up 3 things"). Its expanded cards can load offloaded output | `calls`, `expanded`, `onToggleGroup`, `onToggleCall`, `fullOutputStates`, `onLoadFullOutput` | collapsed, expanded | P2 | Built |
| `DiffCard` | Summary of an edit batch | `summary: DiffSummary`, `quality`, `onOpen`, `onReview` | clean, warnings, blocking | P2 | Planned |
| `PlanCard` | Plan from Plan mode | `plan`, `started`, `editing`, `onRun`, `onChooseMode` | default, editing | P3 | Built |
| `ChecklistPin` | Pinned todo list | `items`, `current`, `expanded`, `onToggleExpanded`, `onDismiss` | collapsed, expanded, all done | P3 | Built |
| `AskUserCard` | Agent's questions as a form: up to 4 questions, radio or checkbox rows, an Other row, Submit and Decide for me | `question`, `answers`, `selections`, `busy`, `failure`, `onOption`, `onOther`, `onOtherText`, `onSubmit`, `onDecide` | open, busy, failed, answered | P3 | Built |
| `RunCard` | Command run with live output. With `compact`, a run that finished cleanly shows one line ("Ran a command", or a short plain command as itself) and opens to the full command and output | `call: ToolCallUi`, `expanded`, `onToggle`, `onRunElsewhere`, `compact` | running, succeeded, succeeded compact (collapsed, opened), failed, killed at limit | P5 | Built |
| `CiRunCard` | CI run status in the transcript | `run: CiRunView`, `onOpenGitHub` | queued, in progress, succeeded, failed, cancelled | P6 | Planned |
| `QualityReportCard` | Findings from the quality gate | `report`, `onOpenFinding` | none, info, warnings, blocking | P8 | Built |
| `ReviewCard` | Second-model review results | `review`, `onOpenFinding` | loading, findings, no findings | P8 | Planned |
| `PrCard` | Pull request status | `pr: PrView`, `onRefresh`, `onOpen` | open with checks pending, passing, failing, merged | P4 | Planned |
| `SystemNote` | Compaction, rewind, mode change markers | `kind` (`SystemNoteKind`) | compaction, rewind, mode change, model change | P2 | Built |
| `ErrorBlock` | Inline error with action | `title`, `body`, `action` | retryable, needs settings, budget reached, interrupted | P1 | Planned |
| `JumpToLatest` | Floating button shown whenever the last row is out of view: a round arrow button, or a pill with "N new" when rows arrived since the reader scrolled up; tapping scrolls to the newest row. App module | `pill`, `onClick` | hidden, icon, count | P1 | Built |

## Composer

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `Composer` | Message input in one row, in a session and on Home alike: plus button, field, mic, and send or stop. It has no mode or model chip. Home passes `inSession` false, which gives a Home placeholder (`hintRes` overrides it, "Ask anything" for a chat) and a plus sheet with Photo, Camera, and File only, because no session exists yet. `isChat` drops the Mention a file row. It also holds the staged photo row, the chips of attached files (`MentionChips`), and the `/` and `@` assist panel. App module | `running`, `onSend`, `onStop`, `supportsImages`, `sendBlocked`, `assist`, `inSession`, `hintRes`, `isChat` | empty, typing, multiline at max, turn running (Stop), staged photo, send disabled | P1 | Built |
| `ComposerBar` | The end of the composer row: the mic button and the send or stop disc. App module | `running`, `canSend`, `onVoice`, `onStop`, `onSend` | send, send disabled, stop | P1 | Built |
| `TetherChip` | Small pill with an optional leading icon and trailing chevron. Design system | `label`, `tone`, `leadingIcon`, `trailingChevron`, `onClick` | neutral, accent, danger | P1 | Built |
| `PlusSheet` | Add to message: Photo, Camera, File, Mention a file, Commands. Camera is added by decision and is not in the prototype. File opens the system picker; a text or code file (up to 100 KB, three per message) is read when you send and goes with the message as a fenced block, so it works in a chat, on Home, and in a project, for any model. App module | `draft`, `supportsImages`, `onDismiss`, `onPick` | each row enabled or off with its reason | P1 | Built |
| `ListeningSheet` | Voice input bottom sheet: a 10 bar waveform, the live transcript, Cancel and Insert text. App module | `state`, `onAllow`, `onTryAgain`, `onInsert`, `onCancel` | requesting, listening, denied, unavailable, failed | P1 | Built |
| `ModeChip` | Shows and changes permission mode. Built as a `TetherChip` in the composer bar: accent for Auto, danger outline for Bypass | `mode`, `onClick` | plan, ask, accept edits, auto, bypass | P3 | Built |
| `ModelChip` | Shows and changes model. Built as a `TetherChip` with a chevron in the composer bar | `model`, `onClick` | default, model without tools (warning) | P1 | Built |
| `AttachmentRow` | Attached images and files. Built for one staged photo inside `Composer`; sending images waits for core image input (issue #207) | `attachments`, `onRemove` | none, one, many | P1 | In progress |
| `CommandSheet` | `/` command list with filter. The query comes from the view model | `commands`, `query`, `loaded`, `failed`, `onPick` | full, filtered, no match | P3 | Built |
| `MentionSheet` | `@` file picker with filter. The query comes from the view model | `files`, `loading`, `failed`, `onPick` | full, filtered, no match, loading | P3 | Built |
| `MentionChips` | Removable chips for the `@` files in the message | `paths`, `onRemove` | default | P3 | Built |
| `ComposeAssistPanel` | Command and mention assist shown over the composer | `deps`, `text`, `cursor`, `onEdit` | command list, mention list, no match, loading | P3 | Built |
| `VoiceInputButton` | Speech to text. Built as the mic icon button in `ComposerBar`, which opens `ListeningSheet` | `onVoice` | idle, sheet open | P1 | Built |
| `SendStopButton` | Send or interrupt. Built as a 40 dp disc inside `ComposerBar`: arrow-up on accent, square while running | `running`, `enabled`, `onSend`, `onStop` | send enabled, send disabled, stop | P1 | Built |
| `SessionTopBar` | Session top bar: menu icon (opens the drawer), title, project and branch subtitle, Review changes, Session menu. App module | `title`, `subtitle`, `onBack`, `onOpenDrawer`, `onReviewChanges`, `onMore` | with subtitle, title only | P1 | Built |
| `EffortSection` | Thinking effort (Model default, Low, Medium, High) at the bottom of the model sheet; shown only for models that report reasoning. Added by decision, not in the prototype. App module | `effort`, `enabled`, `onChoose` | each level, disabled while a turn runs | P3 | Built |
| `LastCrashCard` | The last crash report on About, with Copy and Clear. App module | `report`, `onCopy`, `onClear` | shown only when a report exists | P0 | Built |

## Approvals and modes

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `ApprovalBar` | Pending approval above the composer | `approval`, `busy`, `failure`, `onAllow`, `onDeny`, `onAlwaysAllow` | command, edit, network, push, expanded detail | P3 | Built |
| `AlwaysAllowMenu` | Shows the rule that will be created | `rule`, `busy`, `failure`, `onConfirm`, `onCancel` | default | P3 | Built |
| `DenyReasonSheet` | Optional reason for denial | `reason`, `busy`, `failure`, `onReasonChange`, `onSubmit`, `onCancel` | empty, filled | P3 | Built |
| `McpEnvSheet` | Keys for an MCP server the agent wants to add or change, with the exact target, the host that gets the keys, and one field per key | `target`, `slots`, `busy`, `failure`, `onConfirm`, `onCancel` | empty, filled, busy, failure | P13 | Built |
| `ImportMcpConfigSheet` | Paste a full MCP config, preview its servers, type the keys it only names, import | `state`, `callbacks` | paste, preview, importing, done, problem | P13 | Built |
| `ModePicker` | Sheet listing the five modes with one-line descriptions | `current`, `onPick` | each mode selected | P3 | Planned |
| `BypassConfirm` | Biometric-gated confirmation | `onConfirmed` | prompt, failed | P3 | Planned |

## Status and meters

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `StatusLine` | Model, mode, context, cost, in one plain style for every mode (Bypass shows as the mode name, with no fill or red text). Every part sits in a `StatusCell` with the same 8 dp side padding and a bare middle dot between, so the gaps are even; a tappable cell is 48 dp tall. The model name drops a catalog vendor prefix such as "Google: ". The context breakdown sheet behind the percentage is not built | `status`, `usage`, `modelName`, `onModelClick`, `onModeClick`, `onOpenCost` | normal, offline, near context limit | P1 | Built |
| `ContextMeter` | Context use with breakdown link | `percent`, `onOpenBreakdown` | under 60%, 60 to 80%, over 80% | P1 | Built |
| `CostMeter` | Session cost with budget | `costMicros`, `budgetMicros` | no budget, under budget, near, reached | P1 | Built |
| `CostScreen` | Cost over a chosen range, with a chart and tables | `state`, `onSelect`, `onRetry`, `onBack` | data, load failure | P9 | Built |
| `OfflineBanner` | Offline notice. Code name: `NetworkBanner` | none | hidden, visible | P9 | Built |
| `ProgressLine` | Thin indeterminate progress | `active` | idle, active | P1 | Planned |
| `RunningIndicator` | Small running icon | `label` | animated, reduced motion static | P1 | Planned |
| `StatusBadge` | Pill with a label and an optional icon | `label`, `tone` (`BadgeTone`: neutral, tonal, success, warning, danger), `icon` | each tone | P1 | Built |
| `DashboardCard` | Card on Home: optional title and action, then content. With `rows` set, the content is list rows that pad their own sides: the card adds no side padding, so the title and the row text share one left edge | `title`, `action`, `rows`, `content` | with title, without title, with action, with rows | P1 | Built |
| `HomeScreen` | Home, the start screen: top bar with the menu button (attention dot) and Search, a body of what is missing and the Needs you now card, then the start chip (Start in a project, or the chosen project) and the executor chip, then the real `Composer` without the mode and model chips, with its plus button for images. Send starts a chat, or a project session when a project is chosen, and sends the message once in it. Lives in the app module | `state` (`DashboardUiState`), `attentionCount`, `project`, `handlers` (`HomeHandlers`, with `onDismissFailure` for the dismiss button on a failed session's row), `start` (`HomeStartActions`), `onDismissRestoreBanner` | a chat with a key, a project chosen, no key, a message handed back after a failed start, restore banner | P13 | Built |
| `StatRow` | Three stats side by side with a value, a label, and a plain comparison | `items` (`StatItem`) | one, three | P1 | Built |
| `UsageBarChart` | Bars of tokens per day with axis labels and a text description. Bars only | `values`, `labels`, `contentDescription` | all zero, one day, seven days | P1 | Built |
| `ShareRow` | A label, its share in numbers, and a thin bar | `label`, `share`, `fraction`, `color` | 0%, 62%, 100% | P1 | Built |
| `DataTable` | The table behind a chart, two columns | `headers`, `rows` | default | P1 | Built |
| `StatusMark` | Session state icon: running (turning), done, waiting, failed, idle. Decorative: the row text carries the meaning | `state` (`SessionState`) | each state, reduced motion static | P1 | Built |

## Diff and files

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `DiffView` | Full diff for a batch or the working tree. Unified layout only, no split view | `rows`, `wrap`, `listState` | unified, wrapped, unwrapped, empty | P2 | Built |
| `DiffFileChips` | File list with counts | `files`, `onPick` | default, many (scrolls) | P2 | Planned |
| `DiffHunk` | One hunk with Keep and Undo | `hunk`, `onKeep`, `onUndo` | pending, kept, undone | P2 | Planned |
| `DiffLine` | One line with gutter and marks | `line`, `wrap` | context, added, removed, with finding | P2 | Built |
| `InlineFinding` | Quality finding under a line | `finding` | info, warn, block | P8 | Planned |
| `CheckpointList` | Rewind targets | `checkpoints`, `onRestore` | list, empty | P2 | Planned |
| `RestoreOptionsSheet` | Files, conversation, or both | `onPick` | default | P2 | Planned |
| `FileTree` | Lazy project tree | `nodes`, `onOpen` | loading, full, ignored shown | P2 | Planned |
| `FileViewer` | Read-only highlighted file | `content`, `spans`, `onAsk` | default, large file, binary file notice | P2 | Planned |
| `GitScreen` | Git: Changes, Branches, and History tabs with refresh and a way into the diff | `state`, `onSelectTab`, `onRefresh`, `onOpenDiff`, `onBack` | changes, branches, history, loading, failed, not a repository | P4 | Built |
| `DiffScreen` | Diff for one file or all changes, staged or not, with a wrap toggle | `state`, `onSetStaged`, `onToggleWrap`, `onRetry`, `onBack` | wrapped, unwrapped, empty, failed, truncated | P4 | Built |

## Runs and environments

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `RunConsole` | Full-screen run output | `run`, `onKill`, `onRunElsewhere` | running, finished, killed | P5 | Planned |
| `ExecutorBadge` | Sandbox, Linux, or CI label | `executor` | sandbox, linux, ci | P5 | Built |
| `RuntimePackRow` | Sandbox runtime pack with install state | `pack`, `source`, `onInstall`, `onCancel` | not installed, downloading, ready, failed | P5 | Built |
| `CiRunsList` | Recent CI runs, or a reviewed `tether.yml` proposal with an explicit Add to project action | `runs`, `onOpen`, `proposal`, `onAdd` | loading, list, empty, workflow proposal | P6 | Built |
| `RunsScreen` | Project run history across sandbox, Linux mode, and CI | `viewModel`, `projectName`, `onBack`, `onOpenProjectPicker`, `onOpenLocal`, `onOpenCi`, `onRestart` | loading, no project, empty, failed, local and CI rows | P6 | In progress |
| `RunsRunRow` | One local or CI run with status, command or workflow, metadata, session name, executor badge, and a Stop (running) or Restart (not running) icon on local rows | `row`, `onOpenLocal`, `onOpenCi`, `onStop`, `onRestart` | succeeded, failed, timed out, cancelled, running with Stop, stopped with Restart, CI | P6 | In progress |
| `VaultSyncScreen` | Vault export, import, and folder sync: three sections with a result line each | `viewModel`, `onBack`, `onPickExport`, `onPickImport`, `onPickFolder` | idle, working, done, failed, folder chosen | P11 | Built |
| `AgentChangesSwitches` | The three Agent changes switches on the Skills and memory hub | `viewModel` | loading, off, on, failed and reverted | P11 | Built |
| `SampleSkillsScreen` | The sample skills gallery: one row per bundled skill with Install, Installing, or Installed, and a Sources and licenses row | `viewModel`, `onBack` | loading, list, installing, installed, failed, licenses open | P11 | Built |
| `SkillsScreen` | Searchable skills list with enabled switches and an Add skill quarantine preview sheet; the sheet previews a GitHub or ZIP link, a picked ZIP, or pasted SKILL.md text, and its Sample skills row and the empty list's Browse sample skills button open `SampleSkillsScreen` | `viewModel`, `installViewModel`, `onOpen`, `onSamples`, `onBack` | loading, list, disabled and dimmed, install loading, scan findings, blocked, approved, failed | P11 | Built |
| `RunsFilterMenu` | Executor filter for All, Sandbox, Linux mode, and CI, a `TetherFilterMenu` in the Runs top bar. The project is chosen with the folder button next to it | `selected`, `onSelect` | each selected | P6 | In progress |
| `ReadinessScreen` | Live agent capabilities and missing setup for one project | `viewModel`, `projectName`, `onBack`, `onOpenProjectPicker`, `canFix`, `onFix` | loading skeletons, no project, failed with Try again, ready, issues, project picker, pull to refresh | C15 | In progress |
| `ReadinessIssueRow` | One readiness problem with its fix text and an optional setup action | `issue`, `fixable`, `onFix` | fixable, no route, light, dark, 200% font | C15 | In progress |
| `LinuxSetupCard` | Linux mode setup and status | `state`, `source`, `onInstall`, `onRepair`, `onRemove` | not installed, each setup step, ready, broken, unavailable in `play` | P7 | Built |
| `LinuxBackgroundSettingRow` | Chooses when the Linux foreground notification keeps Linux running | `mode`, `onClick` | while running, whenever installed, 200% font, 320 dp | C14 | In progress |
| `LinuxBackgroundPickSheet` | Two-choice picker for the Linux foreground notification rule | `current`, `onPick`, `onDismiss` | each choice selected, light, dark, 200% font, 320 dp | C14 | In progress |
| `TerminalView` | Linux shell rendering | `frame`, `onInput`, `onResize`, `onCopy` | default, scrollback, alternate screen, failed, not ready | P7 | Built |
| `TerminalKeyRow` | Extra keys above the keyboard | `onKey`, `modifiers` | default, Ctrl held, Alt held | P7 | Built |
| `ServerBar` | Compact process row above the composer with Preview, Stop and a close button that hides the bar until a new server or file preview, plus a preview-ready line for file previews | `state`, `preview`, `onPreview`, `onStop` | one server, two servers expanded, stopped, 200% font, 320 dp | P9 | Built |
| `ServerPreview` | WebView for an owned 127.0.0.1 server with a network icon button, a three-dots menu (Copy address, Stop server), and a stopped state | `url`, `processId`, `network`, `menu`, `onReload` | running, blocked request, network on, server stopped | P9 | Built |

## Settings and providers

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `AppearanceScreen` | Live preview and controls for theme, interface size, text size, accent color, and Tool details (Compact or Full) | `appearance`, `theme`, change lambdas, `onBack` | light, dark, 200% font, narrow, custom picker open | P1 | In progress |
| `WorkspaceScreen` | Shows the effective projects folder and saves the folder used by new projects | `state`, `sharedFolderAllowed`, `onChoose`, `onPathChange`, `onSave`, `onUsePrivate`, `onBack` | private, custom, path error, permission needed, 200% font, narrow | P1 | In progress |
| `ConfirmDestructiveSheet` | The confirmation before a delete: names the thing and its size, what is removed and what stays, optional typed confirmation | `title`, `body`, `details`, `confirmLabel`, `cancelLabel`, `requiredText`, `busy`, `confirmBlocked`, `failureText`, `extra` (a choice shown under the details, such as the switch in Delete all app data) | default, typed text required, busy, blocked, failed, with an extra choice | P12 | Built |
| `StorageBar` | Stacked bar of what Tether uses, by category, with a text legend; neutral tones only | `segments` | populated, empty | P12 | Built |
| `StorageScreen` (`DataScreen`) | The Storage screen: summary, The app, category groups, Where your data lives, Danger zone | `viewModel`, `onOpenCategory`, `onOpenWorkspace`, `onOpenUpdates`, `resetState`, `onReset` | loading, populated, clearing caches, cache failed | P12 | Built |
| `ProjectsStorageScreen` | Projects by size, with delete (typed project name) and, for a project in a chosen folder, Remove from Tether or Delete files too | `viewModel` | loading, empty, deleting, busy, failed | P12 | Built |
| `RewindStorageScreen` | Keep Rewind data for 7, 14, 30, or 90 days or for ever, remove unused data, remove older data now | `viewModel` | loading, saving, cleaning, failed | P12 | Built |
| `HistoryStorageScreen` | Keep chat history for ever, 1 year, 6 months, or 3 months, with a confirmation for a shorter choice | `viewModel` | loading, saving, failed | P12 | Built |
| `LinuxStorageScreen` | Linux mode size by part, remove the download, the previous version, or Linux mode (blocked while it runs) | `viewModel` | not installed, loading, removing, running, failed | P12 | Built |
| `PacksStorageScreen` | Sandbox pack versions with sizes, remove one, or remove old versions | `viewModel` | empty, loading, removing, failed | P12 | Built |
| `DeleteAllDataSection` | The Danger zone row and its typed confirmation; returns the app to a first run | `state`, `sizeBytes`, `onConfirm` | idle, busy, failed, closing | P12 | Built |
| `DataLocations` | Read-only paths and sizes for local Tether data; the projects row opens Workspace folder | `paths`, `usage`, `onOpenWorkspace` | loading, populated, custom projects path | P1 | In progress |
| `AccentSwatchRow` | Built-in and custom accent color choices with selected state | `selectedId`, `customArgb`, `onSelect`, `onOpenCustom` | each swatch selected, custom selected, narrow scroll | P1 | In progress |
| `CustomAccentPicker` | Hue, saturation, and validated hex controls for a custom accent | `initialArgb`, `onAccentSelected` | valid hex, empty hex, invalid length, invalid characters, adjusted color | P1 | In progress |
| `ProviderRow` | Provider with key status: icon, name, subtitle, chevron | `name`, `subtitle`, `status` (`ProviderRowStatus`), `statusDescription`, `onClick` | unset, ok, bad key, network error, blocked | P1 | Built |
| `TestConnectionButton` | Outlined full-width button that starts a key test | `state` (`TestState`), `label`, `onTest`, `enabled` | idle, testing, ok, failed, disabled | P1 | Built |
| `ModelPicker` | Searchable model list with badges | `models`, `selected`, `onPick` | loading, list, filtered, no tools model disabled | P1 | Planned |
| `CapabilityBadges` | Tools, images, reasoning badges | `caps` | each combination | P1 | Planned |
| `GitHubAccountCard` | GitHub sign-in state and token reach | `status`, `onSignOut` | signed out, classic token, fine-grained token, repository access yes or no | P4 | Built |
| `DeviceCodePanel` | OAuth device code with copy and open | `grant`, `expiresAtMillis`, `onOpen` | waiting, expired | P4 | Built |
| `McpServerRow` | MCP server with an enable switch and a Test button. Tool toggles are on `McpServerDetailScreen` | `server`, `testing`, `testResult`, `onOpen`, `onToggle`, `onTest` | connected, error, needs sign in, disabled | P9, P13-45 | Built |
| `McpSignInRow` | The sign-in block of an HTTPS MCP server on its detail screen: Sign in, the wait for the browser with Cancel, Signed in with Sign out, and a failure line with Try again. It shows no token and no client secret | `server`, `state` (`McpSignInState`), `onSignIn`, `onCancel`, `onSignOut`, `onDismissProblem` | needs sign in, starting, waiting for the browser, signed in, failed (each problem), stdio (draws nothing), 200% font, narrow | P13-45 | Built |
| `McpClientIdSheet` | Sheet that asks for a client ID when the login service does not register apps by itself: the redirect address with Copy, the client ID, an optional secret (`SecretField`), Continue, Cancel | `host`, `onSubmit`, `onDismiss` | empty (Continue off), filled, secret filled, 200% font | P13-45 | Built |
| `BudgetEditor` | Session and daily budgets | `daily`, `session`, `canSave`, `saving`, `onDailyChange`, `onSessionChange`, `onSave` | none, set | P9 | Built |
| `BudgetsScreen` | Session and daily budget limits with save and remove | `state`, `onSave`, `onRetry`, `onBack` (plus the field callbacks) | default, saving, load failure | P9 | Built |
| `CostChart` | Bar chart of daily cost | `days` | data, empty | P9 | Built |
| `BatteryGuidance` | OEM-specific battery steps | `oem`, `onOpenSettings` | per OEM, generic | P9 | Planned |
| `ConnectorsScreen` | Settings, Connectors: one row per chat app (Telegram, Discord) with its short status | `telegram` and `discord` (`ConnectorScreenState`), `onOpenTelegram`, `onOpenDiscord`, `onBack` | loading, read failed, not set up, connected, connection error | P13 | In progress |
| `ConnectorScreen` | Set up one chat bot (Telegram or Discord, chosen by `kind`): token, pairing code, linked chats, the background service, and removing the bot | `kind`, `viewModel`, `onBack` | loading, read failed, not set up, token check failed, pairing open, pairing expired, paired, 200% font, narrow | P13 | In progress |
| `LinkedChatRow` | One paired chat with when it paired and an Unpair action | `chat`, `nowMs`, `busy`, `onUnpair` | idle, busy | P13 | In progress |
| `PairingCode` | The six-digit pairing code in the mono face with the time left | `code`, `countdown` | counting down, expired | P13 | In progress |
| `RemoveBotSheet` | Confirms removing the bot: names what is deleted (token, links) and what stays | `state`, `handlers` | default, busy, failed | P13 | In progress |

## Feedback

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `EmptyState` | One sentence and one action | `text`, `action` | default | P1 | Planned |
| `SkeletonRow` | Loading placeholder row | `lines` | 1 line, 2 lines | P1 | Planned |
| `TetherSnackbarHost` | Snackbars (a message with an action) on the inverse surface of the app theme, at the bottom, announced politely | `hostState` | snackbar with action, light, dark | P1 | Built |
| `TetherToastHost` | Toasts (a short message with no action) as a pill on the raised surface of the app theme with a hairline border, at the top below the status bar, announced politely | `hostState` | toast, light, dark | P1 | Built |
| `InlineBanner` | Persistent notice in a screen, announced politely to TalkBack | `text`, `tone` (`BannerTone`: info, success, warning, danger), `title`, `actionLabel`, `onAction` | info, success, warning, danger | P1 | Built |

## Onboarding

| Name | Purpose | Props | States | Phase | Status |
|---|---|---|---|---|---|
| `OnboardingPage` | One onboarding step | `step`, `onBack`, `content` | default | P10 | Built |
| `WorkspaceStep` | Shows the private path and local data paths, with an optional shared folder choice | `state`, `sharedFolderAllowed`, `onChoose`, `onSave`, `onUsePrivate` | private default, custom path, permission needed, skip keeps private | P10 | In progress |
| `ProviderQuickAdd` | Add the first key | `providers`, `onAdd` | empty, one added | P10 | Planned |
| `ProjectQuickStart` | Clone, new, or import | `onPick` | default, GitHub not signed in | P10 | Planned |

## Icons

The full icon list and its meanings are in ui-tokens.md section 13. Icons are added to `designsystem/Icons.kt` only when a component in this registry uses them. The Appearance row uses `palette`. Do not add icons for decoration.

## Rules for changing entries

1. A new component needs a row here in the same PR, with all states listed.
2. Removing a state or prop updates the row and deletes its screenshot test.
3. From P1 on, set status to **Built** only when every listed state has a passing screenshot test in light, dark, and 200% font scale. The P0 components above are Built on a hand check and get their screenshot tests in P1.
4. Set **Changed** when a merged PR alters a Built component's look; set back to **Built** when goldens are updated.
5. Deprecated components keep their row until no code uses them, then the row is deleted.
6. Add a line to the doc changes log in progress-tracker.md.

## Artifacts and scheduled tasks
