# Chat and project sessions

Status: scoped on 7 Dec 2026 from Blair's answers. Not built. Nothing is committed and no GitHub issue exists until Blair says so.

## 1. Why

Home and the drawer's New session both start a session in a project. Blair wants two separate things, like the Claude app has Chat and Code:

- Chat: a general conversation. It is not in a folder or a project. It can write files, but it cannot run code, touch Git, or start a server.
- Project session: a coding session in a project folder. This is what Tether does today.

Blair's decisions, 7 Dec 2026:

| Question | Answer |
|---|---|
| How is a chat stored? | As a session in a hidden private workspace. A chat can be moved into a project later. |
| What can a chat do? | Create files, make artifacts, search the web, use memory and skills, and use the explore helper. |
| What can it not do? | Run commands or servers (no shell at all), Git and GitHub (init, clone, push, pull requests), CI, Linux mode. |
| MCP tools in a chat? | Off, until Blair says otherwise. |

## 2. Words

- **Chat**: a session whose workspace is a private chat folder. The UI never calls it a project.
- **Project session**: a session in a project the user can see.
- **Chat workspace**: one hidden project row with kind `chat`. Every chat belongs to it. It never shows in Projects, Storage, a project picker, or counts.
- **Chat folder**: a private folder per chat, `<chat workspace dir>/<session id>/`. It is the root of the file tools for that chat.

## 3. Data

One new migration, `0027_project_kind.sql`: `ALTER TABLE projects ADD COLUMN kind TEXT NOT NULL DEFAULT 'project' CHECK (kind IN ('project', 'chat'))`. Existing rows stay `project`. There is no new table.

Store changes (`tether-store`):

- `ProjectRecord` gets `kind: ProjectKind` (`Project`, `Chat`).
- `list_projects` returns only `Project` rows, so Projects, Storage, pickers, the drawer, counts, and search stay unchanged. A new `list_all_projects` is not needed.
- `chat_workspace()` returns the chat workspace, creating it the first time (name "Chats", path `chats`, no default model). It is idempotent and safe to call twice.
- `create_chat_session(model, mode, now_ms)` creates a session in the chat workspace.
- `list_chat_sessions()` and `list_archived_chat_sessions()` return its sessions, newest first, with the same pinned and archived rules as `list_sessions`.
- `delete_project`, `archive project`, and rename refuse a `Chat` row.

Core API (`tether-ffi`, `SessionRuntime`):

- `create_chat_session(provider, model_id)` returns a `SessionRecordView`. `SessionRecordView` gets `is_chat: bool`.
- `list_chat_sessions()` and `list_archived_chat_sessions()`.
- `move_session_to_project(session_id, project_id)` (section 5).

Deleting a chat session also deletes its chat folder.

## 4. What a chat can use

`session_tool_runtime` builds the handler list from the session's project kind. For a `Chat`:

| Handler | In a chat |
|---|---|
| `FileTools` (read, write, edit, list, search) | Yes, rooted at the chat folder through the path guard |
| `ExploreTools` | Yes |
| `SessionTools` (questions, plan, tool-result recall) | Yes |
| `WebTools` (web fetch and search) | Yes. Native model web search follows the session switch as today |
| `KnowledgeTools` (memory, vault, skills) | Yes |
| Run tools, `ProcessTools`, `EnvironmentTool` | No. No shell and no sandbox run |
| Git, CI, `github_api` | No |
| MCP tools, Google Workspace | No |

The tool list the model sees must not name a handler that is missing. The system prompt for a chat says it is a chat with a private folder, that it cannot run commands, and that the user can move the chat to a project to run code. The environment block for a chat omits the executor, Linux, Git, and CI lines.

"Artifacts" in a chat means files the agent writes (documents, pages, data, text). The typed Artifacts library (`tether-artifacts`) is not an agent tool today and does not change.

Permission modes still apply to file writes. Plan, Ask, Accept edits, Auto, and Bypass keep their meaning for the tools a chat has. A chat starts in Ask. Bypass is not offered in a chat, because it only matters for tools a chat does not have.

## 5. Move to project

`move_session_to_project(session_id, project_id)`:

1. The session must be a chat, idle, and not archived. The target must be a `Project` row that is not archived to file. Otherwise it returns a typed error.
2. Copy the chat folder into the target project as `from-chat-<first 8 characters of the session id, lower case>/`. Copy, never move, then delete the chat folder only after the copy and the database update both succeed. A failed copy leaves the chat as it was.
3. Set `sessions.project_id` to the target. The session is now a project session: it gets run tools, Git, and CI like any other, and its file tools use the project root.
4. File checkpoints made while the session was a chat are removed. Rewind after a move restores messages only for turns before the move. The UI says so in the move confirmation. Turns after the move checkpoint normally.
5. The session keeps its title, messages, usage, and pin. Its `updated_at` does not change.
6. The note in step 3 can scroll out of the model's view, so the environment report of a moved session repeats it on every turn as one line: the session started as a chat, and files made before the move are in the project folder `from-chat-<id>/` (with a `-2` style suffix when that name was taken). The core finds the folder on disk, so the line holds after a restart.

Paths in earlier messages (for example `notes.md`) now live under `from-chat-xxxxxxxx/`. The core adds one system note to the session after the move naming that folder, so the model finds its files.

A project session cannot be turned back into a chat.

## 6. Android

- **Home** is Chat. The composer starts a chat and its placeholder is "Ask anything". Above it sits one chip, "Start in a project", that opens the project picker. The picker's first row is **Chat** (no project). Picking a project makes the chip name that project and shows the executor chip next to it; Send then starts a project session in it. Picking Chat goes back. The plus sheet and voice input work as in any session; Mention a file and Commands wait for a session.
- **Drawer, New chat** (the round compose button) opens Home with an empty composer: a fresh chat, with no project chosen and no session created until Send. A project session starts from the "Start in a project" chip, a project home's New session button, or the Sessions screen's New session button. That last one uses the project picker (last used project first), as built in `nav/NewSessionLauncher.kt`; with no projects it opens New project.
- **Lists**: Recents, Home, and the drawer show chats and project sessions in one list. A chat row shows a "Chat" label where a project row shows its project. The Sessions screen filter offers All, Pinned, Chats, and Archived.
- **Session screen** for a chat: the subtitle reads "Chat" with no Git branch. There is no Review changes action, no Preview row, and no Mention a file row in the plus sheet. The `/` list leaves out diff, commit, push, pr, run, linux, ci, review, doctor, and init, and typing one of them reads as an unknown command. `/new` starts another chat. The 3-dots menu has a "Move to project" row (section 5). The empty transcript loads card (`SessionLoadsCard`) shows memory and skills only, with no instructions file and no last-session line.
- **Move to project sheet** (`MoveToProjectSheet`): a hint, then the projects, most recent first. A pick moves the chat, shows "Moved to <project>", and reopens the screen, because a session's kind is read when it opens. A busy chat or an archived project shows a banner, and the sheet stays open.
- **Hidden workspace**: it never shows in Projects, Storage, Executors, CI runs, search by project, or any picker. `list_projects` already hides it.
- **Strings** live in `strings.xml`: "Chat", "Start in a project", "Move to project", the move confirmation, and the chat system note.

## 7. Order of work

1. Core, one Codex Luna task: migration, store functions, `create_chat_session`, tool filtering by kind, per-chat folder, `move_session_to_project`, list functions, tests, `just bindings`.
2. Android (Haiku writes, Claude wires): gateway methods, Home as Chat, the project chip, list grouping and filter, session menu row, strings.
3. Docs: `ui-rules.md` (Home, Starting a session), `architecture.md` (session kinds and tools), `project-structure.md`, the tracker, and `session-creation.md`.

## 8. Done when

- A chat starts from Home with no project, writes a file in its chat folder, and answers a web search.
- A chat has no run, Git, CI, MCP, or Google tool: the registry for a chat session lacks them, shown by a test that lists tool names.
- The chat workspace never appears in `list_projects`, project counts, Storage, or a picker.
- Move to project copies the files into the target project, the session then has run tools, and a failed copy leaves the chat unchanged.
- The drawer's New session still starts a project session.
- Blair checks the screens in the emulator.

## 9. Open

- Name of the folder in the target project (`from-chat-xxxxxxxx`) is a default. Blair may want the chat title instead.
- Whether a chat can be pinned and archived like other sessions. This spec says yes, with the same rules.
- Whether chats count toward the Home stats. Default: yes, because usage and cost are per session.
- A chat that has used a shell tool cannot exist, so no rule is needed for old sessions. Sessions made before this change stay project sessions.
