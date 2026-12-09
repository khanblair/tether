# UX redesign brief

Status: brief, written 2026-12-04. No code changes. Nothing here is decided until Blair answers section 12. Source: 26 phone screenshots of the Claude Android app, taken by Blair on 2026-12-04 and kept in `images/claude-images/` (ignored by git).

## 1. What this is

Blair wants Tether to follow the screen organization of the Claude Android app. The target is UX: how content is ordered, where actions sit, which icon means what, and how many taps each job takes. Colors, fonts, and the Velvet Plum tokens do not change. The brand marks of the reference (logo, mascot, serif greeting) are not copied.

The screenshots hold the account email and private project names of Blair. They stay out of git and out of the docs.

## 2. What the screenshots show

| Screen | What it contains |
|---|---|
| Home (new chat) | Empty canvas, one greeting, composer docked at the bottom (plus, mic, voice). Top bar: menu button left, search and one more icon button right. The composer grows when focused and shows a model chip |
| Drawer | Full screen. Four destinations (Projects, Code, Artifacts, Scheduled), a collapsible Pinned group, a flat Recents list, and one bottom row: settings, search pill, new chat |
| Projects list | Pinned and All groups. Row: icon, name, relative date. Search and filter buttons. Round plus button bottom right |
| Projects, selection | Long press selects. Top bar becomes "1 selected" with archive, delete, and an overflow |
| Project detail | Name, description, owner, visibility chip, three tiles (Files, Instructions, Memory), then Recents. Overflow popover: Unpin, Edit details, Change visibility, Archive, Delete |
| Create project | Full sheet: close left, title center, three fields, one wide button at the bottom, grey until the name is filled |
| Artifacts | Rows with thumbnail, type badge on the thumbnail, title, visibility, edit date. Search turns the top bar into a field. Filter popover: scope (All, Pinned, Yours, Shared) and type (nine types) |
| Artifact row menu | Pin, Rename, Duplicate, Copy link, Delete in red after a divider |
| Scheduled tasks | Empty state: icon, one bold line, one helper line, plus button |
| Code | Devices group with Add device, Recent sessions with a status mark, search, overflow, plus button |
| New code session | Environment chip and a Connect GitHub chip above the composer. Environment sheet: Auto (checked), named environments with a gear. Create environment form: name, network access, allowed domains, package managers, setup script |
| Chat | Top bar: back, project and title, two icon buttons, overflow. Collapsed "thinking" rows with a clock icon. One summary row for the work done ("Created 8 files, used artifacts, ran a command"). Result card. Row of small actions under the reply. Overflow popover with eight items |
| Settings | Account card on top, then groups Account and App, then Appearance. Single-choice rows show their value at the right edge. An info button opens a popover with version, policies, licenses, and help |
| Settings pages | Profile, Usage (percent bars with reset time), Notifications (icon, title, one-line description, switch) |

## 3. What works in the reference

1. **Two kinds of screen.** A top-level screen has the menu button on the left. A leaf screen has the back arrow. The same two buttons sit in the same place everywhere.
2. **Large title under round icon buttons.** Every list and settings page has the same header. Titles never fight with buttons for room.
3. **One create button, bottom right.** Projects, sessions, scheduled tasks, and project detail all use the same round button in the thumb zone.
4. **Popover menus for actions, sheets for forms.** The three-dot menu opens a small popover at the button. Destructive items come last, after a divider, in the danger color.
5. **Selection mode.** The top bar turns into "N selected" with batch actions, so clean-up is one pass.
6. **Search in place.** The search icon turns the top bar into a field. It does not open another screen.
7. **Lean drawer.** Four destinations, then your own pinned and recent items, then three actions at the bottom. Settings, search, and new item are always in the same corner.
8. **Composer first.** Home is the composer. Context (environment, GitHub) sits as chips just above it, so a job starts with zero taps before typing.
9. **Work trail in one line.** The chat folds the steps of a turn into one line that expands. The result stays visible as a card.
10. **Settings grouped by purpose, value at the right edge.** Meta items (version, legal, help) leave the list and sit behind the info button.
11. **Empty states have one icon, one line, one sentence.** Nothing else.

## 4. Where the reference is weak

Do not copy these.

| Problem seen | Where | Tether response |
|---|---|---|
| Multi-select and row menus open only by long press | Projects, Artifacts | Rule 7 in ui-rules.md: add a visible Select item and a visible row menu |
| Chat title cut to "Redesig..." beside three buttons | Chat top bar | Two-line title (session, then project and branch). At most two buttons and an overflow |
| Usage bar turns red at 100% with no icon and no next step | Usage | Icon and label with every state, plus the next action (Raise budget, Continue) |
| Dates mix "Nov 13", "2d", and no year | Lists | One rule: relative under 7 days, then "Nov 13", add the year when it is not this year |
| A project named by a raw Windows path | Projects | Name from the folder name, never a full path as a title |
| Unlabeled icon buttons in the top bar | Home | Every icon-only control has a name for TalkBack and a tooltip |
| Model and effort show only while the composer has focus | Home | Tether keeps model, mode, and cost always visible (rule 4) |
| "Claude is AI and can make mistakes." under every reply | Chat | Leave out. It is filler on every turn |
| Grey Create button with no reason | Create project | Show the reason under the field: "Enter a project name." |
| The plus icon means "attach" in the composer and "create" on the round button | Everywhere | Composer plus is only Add to message. Round buttons use a specific icon where one exists (folder-plus, calendar-plus) |
| Home says nothing about what the app can do | Home | Show what the session loads: instructions file, memory, skills, last session (`SessionLoadsCard`). Removed in P13-33: the session menu has What is loaded instead |

## 5. Tether today

From `docs/ui-rules.md` and the code, not run on a device:

- **Home is a dashboard of six cards** (summary, needs you, today, usage for 7 days, recent projects, providers). The composer is not on Home. ui-rules.md section 12 says "open on the work: last session and composer", so the doc disagrees with itself.
- **Starting a session takes three taps before typing**: open the drawer, New session, then the project picker when there is more than one project.
- **The drawer does five jobs.** It has a header with the theme toggle, seven destinations (Home, Projects, Needs attention, Usage and cost, Runs, Artifacts, Scheduled), session search, sessions grouped by project with an archived line, and three bottom items (New session, Settings, Skills and memory).
- **Needs attention is reached only from the bell on Home.** On every other screen nothing says a session is waiting for approval.
- **Settings is about 18 rows in two flat lists** (Profile, Providers, Models, Permissions, Executors, Battery, Readiness, GitHub, MCP, Skills, Quality, Budgets, then Appearance, Drawer, Notifications, Privacy, Storage, About).
- **Spend lives in three places**: the Home usage card, the Cost screen, and the Budgets screen.
- **The session menu is a bottom sheet** with five items. There is no pin, no selection mode, and no filter menu. I found no pin flag for projects or sessions in the store, so pinning needs a core change.
- **Model and mode appear twice** in the docs: in the status line and in the composer bar.

## 6. Target map

| Reference screen | Tether today | Target |
|---|---|---|
| Home (new chat) | Dashboard | Composer-first start screen with project and run-in chips |
| Drawer | Header, 7 destinations, grouped sessions, 3 bottom items | Destinations, Pinned, Recents, bottom row (Settings, Search, New session) |
| Projects | List with a New project sheet | Pinned and All groups, selection mode, plus button |
| Project detail | Project home | Tiles (Files, Changes, Instructions, Memory), Recents, composer, overflow popover |
| Code (devices and sessions) | Drawer sessions and Runs | Sessions list with status groups, plus Runs unchanged |
| Environment sheet | Settings, Executors | Run-in sheet from a chip, with a gear to settings |
| Chat | Session | Same transcript, new top bar, folded work trail, popover menu |
| Settings | Two flat lists | Readiness card, three groups, info popover |
| Usage | Cost and Budgets screens | One Usage screen with meters |
| Notifications | Notifications screen | Grouped switches with a description each |
| Artifacts, Scheduled | Built | Filter popover, row menu, empty states, plus button |

## 7. Screen briefs

### 7.1 Drawer

- Top: Tether name. No theme toggle (Appearance already has the choice).
- Destinations, in this order: **Projects, Sessions, Runs, Artifacts, Scheduled**. Home opens from the Tether name and from Back.
- **Pinned** group, collapsible: pinned projects and sessions.
- **Recents**: sessions in one flat list, newest first. Subtitle is the project name. A status mark shows Running, Waiting, or Failed. Archived sessions move to a filter on the Sessions screen.
- Bottom row, always in place: **Settings** (round), **Search** (wide pill), **New session** (round, primary).
- The menu button on every top-level screen shows a dot when a session needs the user. It replaces the Home-only bell.

### 7.2 Home

- Opens on the composer, at the bottom. Above it, two chips: **project** (last used, tap to change) and **run in** (Auto, tap to change).
- Body, top to bottom, each only when it has content: a **Needs you** strip (up to 3 items, "See all" opens Sessions), a **Continue** row for the last session, and the session-loads card for the chosen project. (P13-33 removed the Continue row and the card from Home.)
- Send creates the session in the chosen project and opens it. This keeps the rule that every start path opens the real session screen.
- With no provider key, the body shows one block and one button: Add a key. No session is created.
- The dashboard cards leave Home. Today and Usage move to the Usage screen. Providers move to Settings. Recent projects live in Projects.
- Top bar: menu button and a search button. No greeting.

### 7.3 Projects and project home

- List: large title, search and filter buttons, **Pinned** and **All** groups. Row: folder icon, name, branch and change count, relative time at the end.
- Round **New project** button opens the existing three-choice sheet (Clone, New empty, Import zip).
- Selection: long press, or the **Select** item in the overflow popover. Top bar shows "N selected" with Archive, Delete, and an overflow (Pin, Edit details). Delete keeps the typed confirmation from P12-11.
- Project home: name, repo and branch, then a row of tiles with counts: **Files**, **Changes**, **Instructions**, **Memory**. Then Recents (sessions). Composer at the bottom. Overflow popover: Pin, Run-in settings, Back up, Archive, then Delete in danger.

### 7.4 Sessions screen

- Replaces the standalone Needs attention screen. Groups: **Needs you**, **Running**, **Earlier**. Filter popover: All, Pinned, Archived. Search in place. Selection mode with Archive and Delete.
- The Updates group of Needs attention (a newer app version) moves to the info popover in Settings and to the About row.

### 7.5 Session screen

- Top bar: back arrow, a two-line title (session title, then project and branch), a **Changes** icon with a count badge (replaces the "Review changes" text), and an overflow.
- Overflow popover instead of the bottom sheet: Pin, Rename, Export as Markdown, Checkpoints (with count), Archive, divider, Delete in danger. Archive and Delete stay off with a reason while a turn runs.
- Work trail: when a turn ends, its finished steps fold into one line ("Edited 3 files, ran 2 commands") that expands. Outcomes stay open as cards: the diff card, the plan card, the PR card, and any error. Anything that waits for the user is never folded. This extends the existing "Read 6 files" group to all tools, so it changes the card rule in ui-rules.md section 3.
- The status line stays (model, mode, context, cost). The composer bar keeps the mode and model chips only if the status line is not tappable. Keep one place for these controls, not two.
- Composer rests as one line (plus, text, mic, send) and grows when focused.
- No disclaimer line under replies.

### 7.6 Run-in sheet

- Opens from the run-in chip on Home, project home, and the session composer.
- Rows: **Auto** (checked, with one line saying what it picks), **Sandbox**, **Linux mode**, **CI**. Each row shows its state from Agent readiness (Ready, Not set up, Needs repair) and a gear that opens that executor's settings.
- The per-project network choice (Ask, Allow, Deny) sits in the executor settings. I found no allowed-domains list in the core, so the reference's domains field is out of scope.

### 7.7 Settings

- Top card: **Agent readiness** summary ("Ready" or "2 things need fixing"). It replaces the account card. Tap opens Readiness.
- **Agent**: Providers (value: "2 of 5 keys"), Models (value: current model), Permissions (value: current mode), Run environments, MCP servers, Skills and memory, Quality checks, Budgets.
- **Accounts**: GitHub, Git identity, Profile.
- **App**: Appearance, Notifications, Privacy, Storage, Battery, Drawer layout.
- Info button in the top bar: popover with version, Check for updates (`full` flavor), Licenses, Privacy policy, Help.
- Appearance: theme as three tiles (Light, Dark, System) with a mini preview, then the existing size and accent controls.

### 7.8 Usage

- One screen, reached from Settings and from the cost segment of the session status line.
- Meter cards: **This session** (spent against the budget) and **Today** (against the daily budget, with the reset time). Then **Last 7 days** with the chart, **By model**, and **Show data**.
- A meter shows percent, an icon, and a label for each state. At the limit it offers Raise budget or Continue. Budget editing opens as a sheet from the meter card.
- Free models show tokens and $0, as the Cost screen does now.

### 7.9 Notifications

- One grouped list. Row: icon, title, one-line description, switch. Rows match what the app sends: Approval requests, Session finished, Scheduled task finished or could not run, CI run finished, and App updates (`full` flavor only).

### 7.10 Artifacts and Scheduled

- Artifacts: thumbnail rows with a type badge, title, and edit date. Filter popover with scope (All, Pinned, Templates) and type. A visible row menu: Pin, Rename, Duplicate, Export, Delete.
- Scheduled: Yours and Templates stay. Row shows next run and last result. Empty state: icon, "No scheduled tasks yet", one sentence, and a **New task** button in the body as well as the round button.

## 8. Flows

| Job | Today | Target |
|---|---|---|
| Start a session | Drawer, New session, project picker, then type | Open the app, type, send |
| Resume the last session | Drawer, find it in a project group | Continue row on Home, or the top of Recents |
| See that something waits for approval | Bell on Home only | Dot on the menu button on any top-level screen |
| Change where code runs | Settings, Executors | Run-in chip, pick a row (2 taps) |
| Check spend | Drawer, Usage and cost, or Settings, Budgets | Tap the cost segment, or Settings, Usage |
| Clean up projects | One at a time in Storage | Projects, Select, Archive or Delete |
| Keep a working set close | Not possible | Pin, then use Pinned in the drawer |

## 9. Icons and placement

Icons come from Lucide only (ui-rules.md section 12). The same concept always uses the same icon. Check `TetherIcons.kt` before adding one. Likely new: pin, archive, square-pen, list-filter, ellipsis-vertical, share, copy, file-diff, folder-plus, calendar-plus.

| Concept | Icon | Where it sits |
|---|---|---|
| Menu (top-level) | menu | Top left, round button |
| Back (leaf) | arrow-left | Top left, round button |
| Search | search | Top right, turns into a field |
| Filter | list-filter | Top right, next to Search, dot when a filter is on |
| More actions | ellipsis-vertical | Top right, opens a popover |
| Create | plus, or folder-plus, calendar-plus | Bottom right, round |
| New session | square-pen | Drawer bottom row, primary |
| Settings | settings | Drawer bottom row, left |
| Changes in a session | file-diff | Session top bar, with a count badge |
| Pin | pin | First item in popovers |
| Archive | archive | Batch bar and popovers |
| Delete | trash-2, danger color | Last item, after a divider |
| Needs you | circle-pause, with label | Session rows and the strip |

Placement rules:

1. Primary action in the bottom half. Top bar holds navigation, search, filter, and overflow only.
2. At most two buttons plus an overflow on any right side of a top bar.
3. Popover for a list of actions. Sheet for a form or a choice with explanation.
4. Destructive items last, after a divider, in the danger color, with a confirmation that names the thing.
5. A gesture is never the only way: every long press has a visible Select or row menu.
6. Row anatomy: leading icon, one-line title, one-line context, trailing time or status.

## 10. Rules that stay

- Cost, model, mode, and context stay visible in a session (rule 4). Bypass shows as the mode name only, with no red status line (Blair, 9 Dec).
- The approval bar stays the strongest element above the composer. Nothing folds it.
- No bottom navigation bar. The drawer stays the only navigation.
- Touch targets stay at 48 dp, except the message action row (decision D41).
- Writing rules, sentence case, verbs on buttons, and `strings.xml` for all text stay.
- Tokens stay. No hardcoded values.

## 11. Build order

Each step ships on its own and passes `just check`. Docs change in the same pull request.

| Step | Work | Needs core work |
|---|---|---|
| R1 | Shared parts: top bars (top-level and leaf, with large title), popover menu, round create button, selection top bar, attention dot on the menu button | No |
| R2 | Drawer, Sessions screen, Needs attention folded in | Pin flag for sessions (migration) |
| R3 | Composer-first Home, project chip, run-in chip, run-in sheet | No |
| R4 | Projects list, selection, project home tiles | Pin flag for projects (migration) |
| R5 | Session top bar, overflow popover, folded work trail | No |
| R6 | Settings regroup, info popover, Usage merge, Notifications, Appearance tiles | No |
| R7 | Artifacts and Scheduled: filter popover, row menu, empty states | No |

R1 comes first because every later step uses its parts. R3 and R5 change what people touch most, so they come before the settings work.

## 12. Decisions for Blair

Recommended answer first.

1. **Home.** Composer-first start screen (recommended), or keep the dashboard. If composer-first, the dashboard cards move to Usage and Settings.
2. **Drawer sessions.** One flat Recents list with the project as a subtitle (recommended), or keep groups by project.
3. **Needs attention.** Fold into Sessions plus a dot on the menu button (recommended), or keep the screen.
4. **Pinning.** Add pins for projects and sessions (recommended, needs a migration), or leave pins out of v1.
5. **Session top left.** Back arrow (recommended), or keep the menu button.
6. **Folded work trail.** Fold finished steps into one line per turn (recommended), or keep one card per tool call.
7. **Theme toggle.** Remove it from the drawer header and keep Appearance (recommended), or keep both.
8. **Large titles.** Use them on every non-session screen (recommended), or keep the 56 dp inline title.

## 13. Docs that change when this is built

- `docs/ui-rules.md`: Layout, Home, Drawer, Theme toggle, Project list, Needs attention, Session, Settings, Cost, and the tool card rule.
- `docs/ui-registry.md`: new entries for the popover menu, the round create button, the selection top bar, the large-title top bar, the tile, and the usage meter card.
- `docs/build-plan.md`: tasks R1 to R7 with a "done when" line each.
- `docs/progress-tracker.md`: a decisions log entry per answer in section 12.

## 14. Build notes for R1 to R3

Written 2026-12-04, while building. Where the build differs from the sections above:

- **Pins.** Built with schema 0025 for sessions and projects. Only sessions show pins so far (drawer Pinned group, Sessions screen). The project pin waits for R4.
- **Drawer.** Usage and cost and Skills and memory stay in the drawer until R6, because the Usage screen and the Settings regroup do not exist yet. Cutting them now would leave those screens without an entry point. The Edit drawer switch for the session list now controls Pinned and Recents. The persisted "attention" flag now controls the Sessions entry.
- **Sessions screen.** Selection offers Pin and Archive. Delete stays in the session menu, because a batch delete needs a confirmation that names each session.
- **Needs attention.** The route stays and opens Sessions, so a saved link still works. The Updates group is one row in Needs you that opens About.
- **Run-in.** The run-in chip names the project's executor and opens Executors settings. The Run-in sheet with readiness per row is not built; it needs a readiness read that Home does not have.
- **Home.** The usage, today, recent projects, and providers cards are gone from Home. The usage source returned no data in every build, so nothing real was lost. The card code stays for the Usage screen in R6.
- **Composer on Home.** It is the real composer. A flag leaves out the plus button and the mode and model chips, because each needs a session. The typed message is held in memory, the session is created through the normal start path, and the new session screen sends it once.
- **Input fields, buttons, and menus.** Added on Blair's request after the first screenshots: the composer is a pill whose corner radius is half its one-line height and whose line turns to the accent on focus; form fields use one component (`TetherTextField`) with the label above; search fields are pills; primary and outlined buttons, chips, and the segmented control are pills. Rules are in `docs/ui-rules.md`, section 4.
- **Plus button on Home.** It stays left of the field. Photo and Camera stage images that travel with the first message; File shows its reason; Mention a file and Commands are not offered until a session exists.
- **Found while checking on the emulator.** The menu dot read a list frozen in the navigation graph, so it never showed (fixed: the routes read observable state). `composerCanSend` required image support to send any text (fixed, with tests). The row menu opened at the row edge instead of its button, and the search bar ignored the status bar inset (both fixed).
- **Not built.** A select (dropdown) form field, because no form needs one yet; the popover menu is the dropdown. The Run-in sheet. Delete in selection mode.

