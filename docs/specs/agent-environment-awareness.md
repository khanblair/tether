# Agent environment awareness: scope

Status: built on branch `feat/agent-environment` on 28 Nov 2026 (see section 10); review pending. Written 28 Nov 2026. Decisions answered by Blair on 28 Nov 2026 (section 8). Base: `main` plus open pull request #225.

## 1. Why this exists

Blair asked an agent: "is it possible to create a repo and push it to github? make it public. display link here". The agent created the repo, tried the git command line twice (both failed with "no executor is available"), switched to the git tools, committed, and then failed to push three times. It then tried to delete `.git/HEAD`, re-initialize the repository, and force push. Blair also saw an earlier session where the agent said it had no executor at all.

The goal: an agent always knows what it can do right now in this phone, this project, and this session, it picks the right tool first, and when one path fails it is told which other path to try. Both ways to use git must work: the built-in git tools and the real `git` command in Linux mode.

## 2. How this was checked

- The saved session of the incident was read from the app database on the emulator (tool calls, results, approvals).
- Three read-only passes over the Rust core and the Kotlin app: how the prompt and the tool list are built and when they change; how `run` chooses an executor and what its errors say; how git works from the command line in Linux mode. Key claims were checked again by hand (marked "checked").
- Not done: no run on a device of the proposed design. "Proposed" marks everything that is not in the code.
- The way Claude Code and Codex do this is described from their documented behavior, not from their source.

## 3. What happened, step by step

| # | Agent action | Result | Why |
|---|---|---|---|
| 1 | `git_status` | "not a git repository; run git_init first" | Correct and helpful |
| 2 | `git_init`, then `github_repo_create` | Worked (the second call after a "sign in" error) | |
| 3 | `run` with `git remote add ... && git add -A && git commit ... && git push` (twice) | "no executor is available for git remote add ...; set up Linux mode or CI" | A command with `&&` is routed to Linux mode first, and Linux mode was not set up (checked). The agent never saw that the git tools exist for this |
| 4 | `git_commit` | Worked | |
| 5 | `git_push` (approved 3 times) | "remote rejected: pack has bad object at offset 12" | A bug in the app's pack writer: any file of 256 bytes or more gets a wrong size in the pack header. Fix in progress on branch `fix/push-pack-header` |
| 6 | `run git fsck`, `delete_file .git/HEAD`, `git_init`, `git_push force` | Failed or blocked | The agent guessed at a repair because the error said "local pack object issue" |

## 4. What the code does today

### 4.1 The prompt

- The system prompt is built again on every turn (`session/turn.rs:45-68`). Its conditional lines depend on which tools exist in the live tool list: `run`, `todo_write`, `ask_user`, `submit_plan`, `github_api`, and the git tools (`prompt/base.rs:47-69`).
- The environment block is `Project`, `Platform: Android`, `Available executors`, `Current branch` (`prompt/builder.rs:67-83`, checked). Executors and branch are never filled in: `prompt_sources` leaves them at their defaults (`tether-ffi/src/sessions.rs:291-305`, checked). So **every session is told "Available executors: none" and "Current branch: unknown"**, even when Linux mode is ready and a branch exists. This is the most likely reason the agent first said it had no executor.
- The block has no working folder, network setting, permission mode, git state, GitHub sign-in, or identity.
- Project instructions (`TETHER.md`, `AGENTS.md`, `CLAUDE.md`) are read again every turn. Memory, the vault slice, and the skills index are frozen per session in the `session_prompt_snapshot` table. Only a new session gets a new snapshot.
- There is no mid-session notice mechanism, except one: a new skill is announced once in the next user message (`turn.rs:213-241`).
- There is no tool that tells the agent what is available.

### 4.2 The tool list

- Tool definitions are computed every turn from a set of handlers that is fixed when the session opens (`sessions/open.rs:143-220`). Linux mode readiness and the CI tools are decided once at open. Only MCP tools are live.
- `run` is always offered, with a fixed `executor` choice of sandbox, linux, and ci. `github_api` is always offered, even when not signed in.
- Changing the model or the mode drops the runner, so the next open re-reads everything except the prompt snapshot. Installing Linux mode while a session is open changes nothing until then.
- The skill catalog inside the session is frozen. A skill that the agent creates, or that the person installs, after the session opened can be listed on disk but `skill_view` cannot load it until the next open. The new `/name` skill commands tell the agent to call `skill_view`, so they hit the same limit.

### 4.3 Where a command runs, and what the agent hears when it fails

- Order in `Router::route` (`executors/router.rs:82-97`): an explicit `executor`, then the project default, then the built-in rules.
- Built-in rules: a command with a pipe, `&&`, redirect, or variable goes to Linux mode, or fails if Linux mode is missing; then `git` as the program is rejected with "git is not a run target; use the git tools"; then npm, cargo, pip, and similar go to Linux mode; then a program that a sandbox pack provides goes to the sandbox; anything else goes to Linux mode. CI is never reachable: `ci_executor()` is `NotConfigured` (checked, `tether-ffi/src/executors.rs:228-230`).
- **Defect, by reading the code and the config default (checked): the project default is always set and is `Sandbox` (`executors.rs:259-272`, `config/mod.rs:165`).** The sandbox counts as available as soon as any pack is installed (`router.rs:260`). From then on every command without an explicit executor, including `npm test`, goes to the sandbox ("uses the project default executor") before the built-in rules run. A command the sandbox cannot run then fails with "sandbox argv was not prepared". Not run on a device: with no pack installed, as on the emulator, the built-in rules apply.
- Errors tell the agent almost nothing about what to do next. "no executor is available for X; set up Linux mode or CI" offers CI, which cannot be set up in this build. Only the git rejection names another path, and it does not name the tools. No run error mentions `github_api` or `web_fetch`. The only hint with a next step is the network one, and it is added only to foreground Linux output.
- Linux mode commands run with a cleared environment: `HOME`, `PATH`, `LANG`, `TMPDIR`, `TERM`. No `GIT_*` variables, no identity, no credentials. With the project network off (the default), proxy variables point to a dead address.

### 4.4 Git, both ways

| | Built-in git tools | `git` command in Linux mode |
|---|---|---|
| Needs Linux mode | No | Yes, plus the project network switch on for anything remote |
| Repository engine | gix, inside the core | The real `git` (installed in the rootfs: `bash curl git nodejs npm python3 py3-pip build-base`; no `gh`) |
| Identity | Saved identity (from GitHub sign-in or Settings) | None. A guest `git commit` has no name or email |
| Credentials | The GitHub token from the vault, added per call, never shown to the model | None. A guest `git push` over HTTPS cannot authenticate |
| Push target | `projects.remote_url` in the database | `.git/config` origin. The two can drift apart |
| Known problem | The pack size bug (section 3, step 5) | The three gaps above |

Whether a repository made by one engine opens cleanly in the other (index format, `safe.directory` under PRoot) is not verified.

### 4.5 Skills, memory, vault

- Skills: index frozen per session; catalog frozen per session (section 4.2); agent-created skills announced once.
- Memory: `MEMORY.md` and `USER.md` load once at session start as a frozen snapshot; writes show from the next session (by design, for the prompt cache). `session_search` is live.
- Vault: a slice of `index.md`, the project map note, and recent `log.md` lines is frozen at session start; the `vault_*` tools read live files. The prompt does not say which part is frozen.
- None of the three tells the agent how fresh it is.

### 4.6 Documents that disagree with the code

- `architecture.md:496` says the actor does not use the snapshot yet; it does. `architecture.md:208` says instructions load at session start; they load every turn. `architecture.md:482` says the prompt tells the agent when to save skills; `prompt/base.rs` has no skill wording.
- `product-scope.md` F10 and `architecture.md` section 5.3 describe CI as the executor fallback and `.tether/config.toml` execution patterns. Neither exists in the code. `project-structure.md:623` mentions `base-packages.txt`, which does not exist.

## 5. How Claude Code and Codex solve this

| Layer | Claude Code | Codex CLI | Tether today |
|---|---|---|---|
| Environment block every session (working folder, platform, shell, date, git repository or not) | Yes | Yes, plus approval policy, sandbox mode, and network access | Partly, and wrong (section 4.1) |
| When the environment changes | A system reminder in the next turn | A new environment message with the changes | None |
| Tool descriptions say when to use the tool and what to use instead | Yes, long and specific (for example "use the dedicated tool, not cat") | Yes | Short, with no cross references |
| Tool errors say what to do next | Often ("read the file first", "retry with more permissions") | Yes (asks to retry with approval) | Rarely |
| Project memory file | `CLAUDE.md`, created by `/init` | `AGENTS.md` | `TETHER.md`, `AGENTS.md`, `CLAUDE.md`; `/init` exists |
| Credentials for git | The person's own git and `gh` login on the machine | Same | Only inside the built-in tools |

The pattern to copy: **one truthful, live environment description; tool descriptions that point to each other; errors that name the next move; and a short notice when something changes.**

## 6. Proposal

One source of truth in the core: an `EnvironmentReport` built live for a session and a project, used three ways: in the prompt, in tool errors, and in the app.

### 6.1 The report

| Group | Fields |
|---|---|
| Workspace | Project name; working folder (`/workspace`); whether the workspace opened (if not, the session is plain chat with no tools, and the report says so) |
| Run | Sandbox: installed packs; Linux mode: ready, not set up, or needs repair; CI: not configured (until it exists); background processes and servers running |
| Network | Per project network switch for Linux mode: on or off |
| Git | Repository: yes or no; branch; remote; GitHub: signed in as a name or not; identity set or not |
| Tools | The tools in this session by group, and for each group what it needs |
| Knowledge | Skills: count and how fresh; memory: loaded at session start; vault: slice loaded at start, tools read live |
| Control | Permission mode and what it allows; Plan mode rules; approval switches for skills, memory, and vault writes |
| Time | Date |

### 6.2 The five layers

1. **A true environment block, every turn.** Rendered from the report, about 12 lines. It replaces the wrong `Available executors: none` line. Example:

   ```
   Project: test project 1 (working folder /workspace)
   Run: sandbox no packs; Linux mode not set up; CI not configured
   Network for Linux mode: off
   Git: repository yes, branch main, remote none, signed in to GitHub as khanblair, identity set
   Mode: Auto (file edits and sandbox runs allowed; other tools ask)
   Skills 11; memory and vault slice loaded at session start
   ```

2. **Tool choice rules in the prompt, driven by the report.** Short, and only for tools that exist and states that are true. For example: "Linux mode is not set up. You cannot run npm, git, or shell pipelines. Use the git tools for git, `github_api` for GitHub, and `web_fetch` for the web, and tell the person that Linux mode is needed for npm." When Linux mode is ready, the rule says the git command works too, and names what it still lacks (section 6.4).
3. **Errors that name the next move.** One hint table in the core maps each failure (no executor, Linux not set up, network off, not a repository, not signed in, push rejected, background run with no network) to one line of advice, appended to the tool result. The "or CI" wording goes away while CI is not configured. This is also where "your push was rejected by the remote; do not delete `.git`, report the error to the person" belongs.
4. **Change notices.** The core compares this turn's report with the last one. If something changed (Linux mode became ready, the network switch moved, the person signed in to GitHub, a skill or MCP server was added or removed, the mode changed), it adds one line to the next user message in the request copy, the way new skills are announced today. The notice is not saved in the transcript.
5. **Live where it is frozen by accident.** Linux readiness and the CI tools are read when the tool runs, not when the session opens. The skill catalog is read again when `skill_view` runs, so a skill made mid-session loads. Memory and vault stay frozen on purpose, and the environment block says so in one line ("memory changes show from the next session; use `vault_search` for current notes").

### 6.3 Extras worth having

- **An `environment` tool** (decided: yes) that returns the report as text, with what is missing and how the person can fix it. A weak model that ignores the block can still ask. (Claude Code and Codex do not have one; it is cheap here, and it is the safest fix for small free models.)
- **An "Agent readiness" screen and a `/doctor` command** in the app. Same report, shown to the person: "Linux mode: not set up (Set up)", "Network: off (Turn on)", "GitHub: signed in", "Memory, vault, skills: ready". Today a person finds out by watching the agent fail. Decided: yes, in the first round, built on the same FFI call.
- **A failure streak hint** (decided: yes). When the same tool fails twice with the same error, the loop adds the hint table's advice and a line that says what not to try (deleting `.git`, force pushing). The loop already blocks repeats; this makes the block explain itself.
- **A project profile** (decided: yes, first round). When a project opens, detect the stack (`package.json` scripts, `Cargo.toml`, Gradle) and add the build, test, and run commands to the environment block. `/init` can write the same facts into `AGENTS.md`.
- **`curl` in the base packages** (decided: yes, about 1 MB), so a model that reaches for `curl` finds it in Linux mode.
- **A contract test.** Every tool in the registry must have a hint entry and a one-line "use this when" description, or the build fails. This stops new tools from shipping without guidance.

### 6.4 Git, both ways

The built-in tools: fix the pack size bug (in progress), then keep them as the path that needs no Linux mode.

The command line in Linux mode needs four things:

1. **Identity.** Pass `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME`, and `GIT_COMMITTER_EMAIL` from the saved identity to Linux mode runs. These are not secrets.
2. **Trust of the workspace.** Set `safe.directory` for `/workspace` through `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_0`, and `GIT_CONFIG_VALUE_0`. To be proven on a device first.
3. **Network.** `git push`, `fetch`, `clone`, and `pull` need the project network switch on. The failure hint and the environment block say so (the network hint today skips background runs).
4. **Credentials for GitHub over HTTPS, in two steps (decided).** Anything the guest can read, the model can read, because it runs commands there as root. So the token is never there by default.
   - **Step 1, the default: no credentials in the guest.** Local git works (commit, branch, merge, rebase, stash, log, diff). Git runs with `GIT_TERMINAL_PROMPT=0` so a missing login fails at once instead of hanging. When a guest `git push`, `pull`, `fetch`, or `clone` fails with a login error ("could not read Username", "Authentication failed", "terminal prompts disabled"), the result gets a hint: "Use `git_push` (it uses the person's GitHub login). If you must use the command line, run the command again with `git_auth: true` and the person will be asked."
   - **Step 2, after step 1 failed: a login for one command, with the person's approval.** The `run` tool gets a boolean argument `git_auth`. It is accepted only when the program is `git`, Linux mode is ready, and the project network is on. The command must match an exact option allow-list for its subcommand (`push`, `pull`, `fetch`, `clone`, `ls-remote`). The approval bar says "Use your GitHub login for this git command" and shows three lines: the exact command, the working folder, and the GitHub remote it will use. The choice is Allow once or Deny, with no "always allow". Before it asks, and again right before the token is read, the host checks four things:
     1. **The network switch is still on.** It can be turned off while the approval waits.
     2. **The repository config holds only allowed keys.** Allowed: core metadata, `remote.<name>.url` and `fetch`, `branch.<name>.remote`, `merge` and `rebase`, and a few `user`, `init`, `pull`, `push`, and `fetch` keys. Refused: any other key, `include`, a line that ends with a backslash, a NUL byte, a lone carriage return, a key on the same line as a section header, a `branch.<name>.remote` that is not a defined remote, and any remote URL that is not `https://github.com/owner/repo`. The parser fails closed, because a parser that reads the file differently from git is a bypass.
     3. **Git uses the repository the host checked.** With a repository, the run sets `GIT_DIR` and `GIT_WORK_TREE`. A `clone` inside a repository cannot be pinned, because clone writes its own repository, so the host refuses a bare-looking folder between the working folder and the repository. With no repository (a first `clone` or `ls-remote`), the host refuses a bare-looking folder on the way up and sets `GIT_CEILING_DIRECTORIES=/`.
     4. **The host-side baseline matches.** It covers git, its remote helpers, `/bin/sh` and the BusyBox file it points to, the loader and its path files, the whole `etc/ssl` folder, the listed libraries, and the askpass script. A mismatch tells the person to remove Linux mode and set it up again. Repair never rewrites the baseline unless it installed packages. The saved file has a version. When an app update monitors more files, a baseline from an older version is accepted if every file it already covered is unchanged (the askpass script is the one exception, because the app writes it), and it is saved again with the new version and the new files. A baseline from a newer app is refused.

     The process runs `/usr/bin/git` with `PATH=/usr/bin:/bin`, `GIT_ALLOW_PROTOCOL=https`, no system or global config, no hooks, no credential helper, no proxy, and no prompts. The token goes to that one process through `GIT_ASKPASS`, a small script that answers only prompts for the host `github.com` and not lookalike hosts. The token is replaced with `***` in the tool result and in the saved transcript, also when it is split across output chunks. Residual risk: the guest runs as root, so a guest that was compromised before the baseline was first recorded, or a library that is not in the baseline list, can still read the token, and the baseline is checked before the run, not during it. The approval shows the exact command, folder, and remote.
5. **One remote.** `git_push` should read the remote from `.git/config`, or the database copy should be refreshed after a command line `git remote` change, so the two cannot drift.

### 6.5 Asking the person questions

Blair asked for a way for the agent to ask a few questions and get answers, with radio buttons, checkboxes, and an "Other" choice, like the question form Claude Code shows. Tether already has a small version, so this extends it.

**What exists** (`tether-engine/src/tool_loop/session_tools/mod.rs`, `session/cards/AskUserCard.kt`, `tether-ffi/src/questions.rs`):

- A tool `ask_user` with one `question`, a list of plain `options`, and a flag `allow_free_text`. The tool refuses the call when `allow_free_text` is missing, so a weak model that leaves it out gets an error.
- The app shows a card: the question, one tappable row per option, and an optional text field with a Send button. The answer is one string. The core returns "The user chose: X" or "The user answered: Y" to the model.
- While it waits the session shows "needs approval", and a notification is sent when the app is in the background. If nobody can answer (a non-interactive run) the model is told to continue with its best assumption and say which one.
- The tool description is one line, and the prompt does not say when to ask.

**What is missing next to the form in this chat:**

| Gap | Effect |
|---|---|
| One question per call | The agent asks three related questions one after another, and each round trip costs a turn |
| Single choice only | No checkboxes for "which of these do you want" |
| Options are bare labels | No description, no "recommended" marker, no short heading |
| "Other" is a flag, not a standing row | The person cannot always type their own answer |
| The answer is one string | The model parses prose; a card with several questions cannot report each answer |
| No skip | The person cannot say "decide for me" |
| No guidance on when to ask | Small models either never ask or ask in plain text |

**Proposed `ask_user` version 2**, compatible with the old shape (a call with `question` and string `options` still works):

- Input: `questions`, 1 to 4 items. Each item: `question`, `header` (up to 12 characters, shown as a chip), `multi_select` (default false), `options` (2 to 4 items, each a label of up to 60 characters and an optional `description` of up to 140 characters; the agent puts its recommended option first and ends the label with "(Recommended)"), and `allow_other` (default true, a standing "Other" row with a text field). `allow_free_text` becomes optional and means the same as `allow_other`.
- The app shows one card for all the questions: radio rows for single choice, checkbox rows for multiple choice, each row with its description, an "Other" row, a Submit button that turns on when every question has an answer, and a "Decide for me" button. After Submit the card shows the chosen answers and no controls.
- The answer goes back as a structured list (one entry per question: the labels chosen, the text typed, or skipped). The text the model sees is one short block per question, for example `Git login (single): chose "Ask me each time"`. The FFI gets a new call `answer_questions` with that list; `answer_question` stays for old cards.
- Prompt guidance, in the `ask_user` description and one prompt line: ask only when a decision blocks the work and the answer is not in the project; recommend an option; group related questions in one call; never ask in plain text when this tool exists.
- Plan mode keeps allowing it. The notification for a waiting question stays.
- Limits: 4 questions, 4 options, 4,000 characters of free text (as today). A call over the limits is refused with a message that says the limit.

## 7. Work breakdown

| # | Task | Where | Depends on | Done when |
|---|---|---|---|---|
| 0 | Fix the pack size bug; add a prompt line for the git tools | tether-vcs, prompt | none (in progress) | A real `git index-pack` accepts packs with objects from 0 to 300,000 bytes |
| 1 | `EnvironmentReport`, built live; render the block; fix executors and branch | tether-engine, tether-ffi | none | The block shows Linux "ready" after setup and "not set up" before, in tests; a prompt test for each state |
| 2 | Router fixes: project default; `git` with shell operators; error text and the hint table; drop "or CI" | tether-engine | 1 | Router tests for each rule; `npm test` goes to Linux mode with a pack installed; every error in section 4.3 carries a next move |
| 3 | Make readiness and the skill catalog live | tether-ffi, tether-engine | 1 | Linux mode installed mid-session works on the next `run`; a skill created mid-session loads with `skill_view` and `/name` |
| 4 | Change notices | tether-engine | 1 | A test flips Linux readiness, the network switch, GitHub sign-in, and a skill between two turns and sees one notice line each |
| 5 | Git on the command line in Linux mode: identity, safe directory, `GIT_TERMINAL_PROMPT=0`, network hint, remote source; the two-step login (`git_auth`, askpass, redaction); `curl` in the base packages | tether-linux, tether-engine, tether-ffi | 2 | On a device: `git init`, `commit` from the command line; a command line `git push` fails with the hint, then succeeds with `git_auth` after approval; the token never appears in a result or the transcript; `git_status` through the tools in the same folder, and the other way round |
| 6 | Readiness screen, `/doctor`, optional `environment` tool | tether-ffi, Android | 1 | The screen shows the report and each Set up button opens the right settings screen |
| 7 | Contract test, failure streak hint, project profile, `environment` tool, docs and tracker | tether-engine, tether-ffi | 1, 2 | Build fails when a tool has no hint; the profile shows the build and test commands for a `package.json` project |
| 8 | `ask_user` version 2: schema, validation, structured event and answer, output text, prompt guidance | tether-engine, tether-ffi | none | Old calls still work; a call with 3 questions, one multi select, returns one block per question; limits are refused with a clear message |
| 9 | `ask_user` version 2 in the app: the form card with radios, checkboxes, Other, Submit, Decide for me, and the answered view | Android | 8 | The card works on a 320 dp phone, with TalkBack labels, and the answered card shows the chosen labels |

Order: 0 (in review), then 1 to 4 (core, one pull request), then 5, then 7, then 8 and 9 (a second pull request, independent), then 6.

Who writes it (Blair, 28 Nov 2026): Codex (Luna) writes every task, core and Android. Haiku takes over a task only if Codex fails it. Codex cannot run the Gradle checks in its sandbox, so the main session runs them and sends failures back. The device checks stay with Blair.

## 8. Decisions

Answered by Blair on 28 Nov 2026:

- **D1.** Git login from the command line: step 1 no credentials in the guest, and when that fails, step 2 a login for one command with the person's approval (section 6.4). Both are built.
- **D2.** The readiness screen and `/doctor`: yes, in the first round.
- **D3.** The `environment` tool: yes.
- **D4.** `curl` in the base packages: yes.
- **D5.** Project profile detection: yes. Failure streak hint: yes.
- **D6.** The question tool: scope it and add it (section 6.5).
- **D7.** Codex (Luna) writes every task; Haiku only if Codex fails.

## 9. Not in scope

- A CI executor. Until it exists the report says "CI not configured".
- Changing how memory and vault snapshots work (the freeze is deliberate).
- A skills hub, a new tool for the agent to install skills from a URL (tracked separately).
- Telemetry that leaves the phone.

## 10. What was built, and what differs from the plan

Tasks 1 to 9 of section 7 are built. Differences:

- Task 5 came in two parts. The first part (identity, no prompts, `safe.directory`, one remote, `curl`) landed first. The `git_auth` login came with its own review, which led to a second round: an exact option allow-list instead of a deny-list, git run by its absolute path with `PATH=/usr/bin:/bin`, and a host side baseline of git and its libraries that is checked before the token is read.
- The failure streak hint, the `environment` tool, `/doctor`, the readiness screen, project profile detection, and the `ask_user` form follow sections 6.3 and 6.5. The Android text cap for the Other row is 500 characters; the core allows 4,000.
- Not built: a CI executor (the report says "CI not configured"), a `git` shim that moves network commands into the core, and any change to the frozen memory and vault snapshots.
- Not verified on a device: the `git_auth` flow against GitHub from Linux mode, `safe.directory` under PRoot, the real `curl` after a Linux mode setup, and the screens.

### Fixes after the `gpt-6-sol` review (28 Nov 2026)

A read-only review of the branch found 3 blockers, 7 majors, and 2 minors. All are fixed, and a second read of the fixes found two more gaps (a section header with a key on the same line, and `git clone` inside a repository), which are fixed too:

- The repository config check, `GIT_ALLOW_PROTOCOL=https`, no global or system config, and the repository pin (section 6.4).
- `/bin/sh`, BusyBox, and the askpass script are in the baseline, and the askpass script no longer answers a lookalike host such as `github.com.evil.example`.
- The streaming redactor never cuts inside a secret, so a token that straddles a chunk boundary is not emitted in pieces.
- The network switch is read again right before the token is read, and the approval shows the working folder and remote.
- A baseline mismatch tells the person to remove Linux mode and set it up again; Repair never rewrites the baseline unless it installed packages.
- Project names and other free text are cleaned and quoted before they enter the environment block.
- A project default of Sandbox no longer captures a command that the sandbox cannot run.
- `ask_user` shares its answer budget between the questions (16,000 characters in all) and refuses a blank Other answer.
- The network Fix button on the readiness screen opens Executors for the project it shows.
