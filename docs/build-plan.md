# Build plan

Status: draft 0.2, 18 Nov 2026.

## How to use this plan

- Work phase by phase. A phase starts when every task in the previous phase is done or explicitly moved, with the move recorded in progress-tracker.md.
- Task IDs are stable: `P<phase>-<number>`. Never reuse or renumber an ID; add new tasks at the end of a phase.
- A task is done only when its "done when" line is true and its tests pass in CI.
- Each task names the feature (F-number from product-scope.md) it serves.
- Status lives in progress-tracker.md, not here. This file changes only when scope changes.
- AI agents take one task at a time, read its dependencies first, and do not start tasks from a later phase.

## Milestones

| Milestone | Phases | Outcome |
|---|---|---|
| A. Talks | P0, P1 | The app chats with all five providers and keeps sessions |
| B. Edits | P2, P3 | The agent edits a project under permission control with diffs and rewind |
| C. Ships | P4, P5, P6 | Git, GitHub, sandbox, and CI: a phone-only bug fix reaches a merged PR |
| D. Complete | P7, P8, P9, P11 | Linux mode, quality gate, long runs, MCP, skills, memory, and the vault |
| E. Release | P10 | v1.0 on GitHub Releases (`full`) and Google Play (`play`) |

Phase order: P11 runs before P10. Phase IDs are stable and P10 (Release) was written first, so skills and memory took the next free ID and sit before the release in the sequence.

## P0. Foundations

Goal: an empty app that calls into the Rust core, with all repo tooling in place.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P0-01 | Create repo layout from project-structure.md | n/a | Every top-level folder exists; README links docs | n/a |
| P0-02 | Rust workspace with all crates as empty libs | n/a | `cargo build` passes for host, `aarch64-linux-android`, `x86_64-linux-android` | P0-01 |
| P0-03 | `tether-ffi` with UniFFI and one `version()` function | n/a | Kotlin calls `version()` on device and shows it | P0-02 |
| P0-04 | Gradle setup: version catalog, convention plugins, modules | n/a | `./gradlew assembleFullDebug assemblePlayDebug` passes | P0-01 |
| P0-05 | `tether.rust-core` convention plugin: cargo-ndk builds `.so` per ABI and packages it | n/a | Clean build from scratch produces a working APK | P0-03, P0-04 |
| P0-06 | Token pipeline: `tokens.json` to `Tokens.kt` | n/a | Changing a color in JSON changes the app after build | P0-04 |
| P0-07 | `TetherTheme` with light and dark schemes, fonts, type scale | n/a | Theme follows the system setting and the in-app override; checked by hand in both themes. Screenshot tests move to P1-19 | P0-06 |
| P0-08 | Navigation shell with placeholder screens for every route | n/a | All routes reachable; back stack correct | P0-07 |
| P0-09 | CI workflow `ci.yml` with rust, tooling, bindings, and android jobs | n/a | Green on main | P0-05 |
| P0-10 | `tools/slop-lint` first version: word list and patterns over `docs/` and `strings.xml` | F12 | Fails on a fixture with banned words; passes on current docs | P0-02 |
| P0-11 | Smell checks in CI: clippy thresholds, detekt config, file length script | F12 | Thresholds match code-standards.md; the file length script fails on an over-limit file (self test) | P0-09 |
| P0-12 | `CoreClient` event bus skeleton with a test event | n/a | A test event from Rust reaches a Compose screen | P0-03 |
| P0-13 | Fixture proofs that Clippy and detekt fail on an over-limit function | F12 | A fixture crate and a fixture Kotlin file each fail their check in CI | P0-11 |
| P0-14 | Docs site on GitHub Pages, built from `docs/` | n/a | The site deploys on a push to `main`; every link between pages resolves | P0-09 |
| P0-15 | Brand assets: logo, adaptive launcher icon, exported icons | n/a | The launcher shows the logo on a device; PNG exports exist for Play, web, and social cards | P0-04 |
| P0-16 | Release workflow that builds and signs both flavors | n/a | A release build of both flavors is signed in CI; the job fails with a clear message when signing secrets are missing | P0-09 |
| P0-17 | Commit size check in CI and `just commits` | n/a | A 16 file commit fails the check (self test); pull requests run it | P0-09 |
| P0-18 | Mobile UI prototype in `tools/prototype` | n/a | Every screen in ui-rules.md has a frame; Blair has reviewed it in a browser | P0-07 |
| P0-19 | Publish a signed release automatically when the core version changes | n/a | Merging a version bump to `main` publishes a GitHub Release with the signed `full` APK, the `play` bundle, and `SHA256SUMS`, with no manual tag and no draft | P0-16 |
| P0-20 | App name is "Tether" in both flavors, shipped as release `v0.0.2` | n/a | The installed `full` APK shows "Tether" as its label; `v0.0.2` is the latest release | P0-19 |

Testing approach: build checks on every ABI; one instrumented test that loads the native library; the theme checked by hand in both modes (screenshot tests are P1-19); slop and smell fixtures that must fail.

## P1. Providers and sessions

Goal: chat with every provider, stream text, persist and resume sessions, show cost.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P1-01 | `tether-types` message, part, event, usage, error types | F3 | Types compile and export through UniFFI | P0-12 |
| P1-02 | `tether-store` schema 0001 and migrations runner | F3 | Fresh install and re-open both work; migration test passes | P1-01 |
| P1-03 | `tether-secrets` with Keystore wrap and unwrap callback | F19 | Key stored, app restarted, key read back; file contains no plaintext | P0-12 |
| P1-04 | SSE parser and provider trait | F1 | Parser passes recorded-stream tests including split chunks | P1-01 |
| P1-05 | Anthropic adapter: streaming, tool calls, usage, caching headers | F1, F14 | Fixture tests pass; live smoke test passes nightly | P1-04 |
| P1-06 | OpenAI adapter (Responses API) | F1 | Same as P1-05 | P1-04 |
| P1-07 | Gemini adapter | F1 | Same as P1-05 | P1-04 |
| P1-08 | OpenAI-compatible adapter; DeepSeek and OpenRouter configs | F1 | Same as P1-05 for both providers | P1-04 |
| P1-09 | Model catalog fetch, cache, capability flags, pricing | F1, F17 | Picker data shows context, price, badges for each provider | P1-05..08 |
| P1-10 | Provider settings screen: key field, test connection, status | F1 | Each state (ok, bad key, network, blocked) shown correctly | P1-03, P1-09 |
| P1-11 | Session actor and plain chat turn (no tools) | F3 | Message streams; session survives app kill and reopens | P1-02, P1-05 |
| P1-12 | Transcript UI: user message, agent text, Markdown, code blocks | F3 | 500-message session scrolls with no frames over 16 ms | P1-11 |
| P1-13 | Composer: input, send, stop, model chip, attachments row | F3, F18 | Send and stop work; long text wraps up to 40% of screen | P1-12 |
| P1-14 | Status line: model, mode placeholder, context meter, cost | F3, F17 | Values update after each turn | P1-11 |
| P1-15 | Sessions list, rename, search | F3 | Search finds text in old messages | P1-11 |
| P1-16 | Image attachments for capable models | F18 | Image reaches the model; disabled with reason on others | P1-13 |
| P1-17 | Voice input | F18 | Speech fills the composer; editable before send | P1-13 |
| P1-18 | Log redaction layer and S7 test | F19 | Test with all key formats finds zero leaks in logs and export | P1-03 |
| P1-19 | Screenshot tests for the P0 components in light, dark, and 200% font scale | n/a | Roborazzi goldens for `PrimaryButton`, `TetherTopBar`, and the theme pass in CI | P0-07 |
| P1-20 | In-app updates for the `full` build | F19 | Settings > About > Updates checks the latest GitHub Release and shows its notes. In `full` it downloads the APK, verifies it against `SHA256SUMS`, and installs it over the running app; `play` links to Google Play instead. The app also checks at start (at most every 12 hours) and shows a dot on the bell and an Updates item in Needs attention (P1-21) when a newer version exists | P1-10 |
| P1-21 | App shell: Home dashboard, drawer, and Needs attention | F2, F17, F19 | The app opens on a Home dashboard (summary line, Needs you now, Today, Usage for 7 days with a by-model split, Recent projects, Providers); the menu opens the drawer (Home, Projects, Needs attention, Usage and cost, Runs, sessions, Settings, Skills and memory) whose header holds a System, Light, Dark theme toggle; the bell opens Needs attention with a dot when something needs the user; back buttons are arrows; toasts and snackbars follow the app theme; no bottom bar and no system action bar; every build shows real data and empty states, never sample numbers (the debug sample source was removed on 2026-11-28) | P1-20 |
| P1-22 | First usable loop: create a project, start a session, chat | F2, F3 | In a release build, New empty project creates a project that survives a restart and shows in the Projects list; New session on a project picks the first provider with a saved key and the first model in its saved list, opens the session, and a typed message streams a reply into the transcript; Stop works; a missing key or model list says what to do instead of failing. Plain chat only: the session opens without tools until approvals ship (P3) | P1-10, P1-11, P1-12, P1-13, P1-15, P2-01 |

Testing approach: recorded provider streams as fixtures; contract tests per adapter for text, tool call, error, rate limit, and malformed chunk; nightly live smoke test per provider with cheap models; Compose UI tests for transcript and composer; macrobenchmark for scroll.

## P2. Workspace, tools, diffs

Goal: the agent reads and edits a project, and the user reviews and rewinds changes.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P2-01 | Projects: create empty, import zip, export zip | F2 | Round trip of a zip keeps every file byte-identical | P1-02 |
| P2-02 | Path guard with canonicalization and symlink checks | F4 | Escape test suite (20 cases) all rejected | P2-01 |
| P2-03 | File index, glob, grep with ignore rules | F2, F4 | Grep over 10,000 files under 500 ms p95 on reference device | P2-02 |
| P2-04 | Read tools: read_file, list_dir, glob, grep | F4 | Tool fixture tests pass | P2-03 |
| P2-05 | Edit tools: write, edit, multi_edit, move, delete | F4 | Exact-match failures return clear errors; no partial writes | P2-02 |
| P2-06 | Tool loop in the turn: schema validation, results, truncation | F4 | Agent completes a 5-step read and edit task on a fixture repo | P2-04, P2-05, P1-11 |
| P2-07 | Edit batches and checkpoints with blob store | F9 | Each batch stores prior content; blobs deduplicate | P2-06 |
| P2-08 | Rewind: files, conversation, or both | F9 | All three options restore the expected state in tests | P2-07 |
| P2-09 | Tool call cards in the transcript | F3, F4 | Each tool state renders; output collapses past 24 lines | P2-06 |
| P2-10 | Diff card and diff view with per-hunk Keep and Undo | F9 | Undoing one hunk leaves others intact | P2-07 |
| P2-11 | File tree and file viewer with syntax highlighting from core | F2 | 5,000-line file opens under 300 ms | P2-03 |
| P2-12 | Instructions loading: TETHER.md, AGENTS.md, CLAUDE.md, global | F8 | Order and fallbacks match product-scope.md | P2-06 |
| P2-13 | Project home screen | F2 | Shows branch, changes, last session, executor | P2-01 |

Testing approach: path guard property tests; edit tools against fixture files with edge cases (CRLF, BOM, no trailing newline, binary files); engine integration tests driving a scripted fake provider; UI tests for diff hunk actions.

## P3. Control

Goal: permission modes, approvals, plan mode, commands.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P3-01 | Permission table and rule matching in the engine | F5 | Every cell of the mode table in product-scope.md has a test | P2-06 |
| P3-02 | Approval bar UI with Allow, Deny, Always allow, deny reason | F5 | Rules created by Always allow apply in later turns | P3-01 |
| P3-03 | Mode chip and picker; Bypass asks for the screen lock when the phone has one (shown as the mode name only, no red status line, since 9 Dec) | F5 | Bypass turns off at session end | P3-01 |
| P3-04 | Plan mode and plan card with Run, Edit, Keep planning | F6 | Plan mode blocks edits in tests; Run switches mode | P3-01 |
| P3-05 | `todo_write` and pinned checklist | F6 | Checklist updates live and collapses to the current step | P2-06 |
| P3-06 | `ask_user` tool with tappable options | F4 | Answer returns to the model as the tool result | P2-06 |
| P3-07 | Slash command sheet and built-in commands | F7 | Every command in product-scope.md works | P3-01 |
| P3-08 | `@` file mention picker | F7 | Mentioned file content reaches the model | P2-03 |
| P3-09 | Custom commands from `.tether/commands/` | F7 | `$ARGUMENTS` substitution works | P3-07 |
| P3-10 | `.tether/config.toml` loading and merge order | F8 | Global, project, session precedence tested | P2-12 |
| P3-11 | `/init` generates TETHER.md as a reviewable diff | F8 | Output passes slop rules for writing | P3-07 |

Testing approach: table-driven permission tests; UI tests for approval flows; scripted fake provider for plan mode and ask_user.

## P4. Git and GitHub

Goal: clone, branch, commit, push, PR, with guards.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P4-01 | GitHub OAuth device flow and token storage | F11 | Sign in on a real account; token survives restart | P1-03 |
| P4-02 | Personal access token alternative | F11 | Token validated and scopes listed | P4-01 |
| P4-03 | Clone public and private repos; shallow option | F2, F11 | 200 MB repo clones shallow on mobile data without crash | P4-01, P2-01 |
| P4-04 | Status, diff, log tools | F11 | Match git CLI output on fixtures | P4-03 |
| P4-05 | Branch and commit tools; `tether/<slug>` default branch | F11 | Commits authored with the user's GitHub name and email | P4-04 |
| P4-06 | Push with guards (default branch, force, remote delete) | F11 | Guards ask in every mode as specified | P4-05, P3-01 |
| P4-07 | PR create and PR card with checks and comments | F11 | PR opens with a slop-checked description | P4-06 |
| P4-08 | Commit message drafting with slop check and edit step | F11, F12 | Banned words are flagged before commit | P4-05, P0-10 |

Testing approach: gitoxide operations against local fixture repos; GitHub API calls against recorded responses; one nightly live test on a dedicated test repo.

## P5. Sandbox

Goal: run Python, JavaScript, and SQLite on the phone inside WASM.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P5-01 | Wasmtime engine, config, module cache | F10 | Engine starts once per process; cached module loads under 20 ms | P0-02 |
| P5-02 | Runtime pack builds for Python, QuickJS, SQLite | F10 | Packs build in CI and produce the signed manifest | P5-01 |
| P5-03 | Pack download, signature and hash checks, precompile on device | F10 | Tampered pack is rejected in test | P5-02 |
| P5-04 | WASI context: `/workspace` mount, env without secrets, stdio streaming | F10 | Script writes a file visible in the workspace; env has no key | P5-01 |
| P5-05 | Limits: memory, epoch time limit, output cap | F10 | Infinite loop stops at the limit; app stays responsive | P5-04 |
| P5-06 | `run` tool and router with sandbox only | F10 | `python -m pytest` on a pure-Python fixture passes | P5-05, P2-06 |
| P5-07 | Run card and run console | F10 | Live output streams; exit code and time shown | P5-06 |
| P5-08 | Sandbox benchmarks in `core/benches` | F10 | Cold start p95 under 100 ms on the reference device | P5-06 |

Testing approach: sandbox escape tests (reading outside `/workspace`, reading env, network without permission); limits tests; benchmark gates in nightly.

## P6. CI executor

Goal: run anything through GitHub Actions and feed results back to the agent.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P6-01 | `tether.yml` workflow template and proposal as a diff | F10 | Workflow accepts a command input and runs it | P4-06 |
| P6-02 | Dispatch, run lookup, polling with backoff | F10 | Run status updates in the transcript | P6-01 |
| P6-03 | Log fetch, trimming, failure parsing to file and line | F10 | Python, Jest, Cargo, and Gradle failures parse on fixtures | P6-02 |
| P6-04 | Router fallback to CI with reasons | F10 | Unsupported sandbox command routes to CI with a stated reason | P6-02, P5-06 |
| P6-05 | CI runs list screen and `/ci` | F10 | Lists last 20 runs with status | P6-02 |
| P6-06 | Milestone check: fix a failing test in a real repo from the phone, push, CI green, PR opened | F10, F11 | Done on the reference device with no PC involved | P6-04, P4-07 |

Testing approach: recorded Actions API responses; parser fixtures per test framework; the P6-06 end-to-end check recorded on video for the release notes.

## P7. Linux mode

Goal: an Alpine userland on the phone for package managers and compilers (`full` flavor).

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P7-01 | Build PRoot and talloc for arm64 and x86_64 as `lib*.so` | F10 | Binaries run from `nativeLibraryDir` on Android 10 through the latest release | P0-05 |
| P7-02 | Root filesystem manifest, download, verify, extract | F10 | Setup completes on Wi-Fi in under 2 minutes on the reference device | P7-01 |
| P7-03 | Base package install and repair flow | F10 | Repair fixes a deleted binary | P7-02 |
| P7-04 | Command runner: bind `/workspace`, env scrub, streaming output, kill | F10 | `npm install && npm test` runs on a fixture | P7-03 |
| P7-05 | Per-project network toggle and first-use prompt | F10 | Network off blocks `apk add` and `npm install` with a clear error | P7-04 |
| P7-06 | Router includes Linux mode | F10 | Package manager commands route to Linux mode when installed | P7-04, P6-04 |
| P7-07 | Linux mode setup screen and `/linux` shell | F10 | Shell accepts input with a terminal keyboard row | P7-04 |
| P7-08 | MCP stdio servers through Linux mode | F16 | A sample stdio server's tools appear and work | P7-04, P9-06 |
| P7-09 | `play` flavor stub and tests | F10 | `play` build has no PRoot binaries and shows "not available in this version" | P7-01 |

Testing approach: device matrix test on Android 10, 12, 14, and the latest release; escape tests (no access to other projects or `files/secrets/`); kill and cleanup tests.

## P8. Quality gate

Goal: code smell and AI slop checks on every edit batch, plus second-model review.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P8-01 | Tree-sitter grammar loading for the bundled language list | F12 | Each grammar parses its fixture file | P2-07 |
| P8-02 | Rule trait, registry, changed-range filtering | F12 | Rules only report findings in changed regions | P8-01 |
| P8-03 | Smell rules with thresholds from code-standards.md | F12 | Each rule has a passing and a failing fixture | P8-02 |
| P8-04 | Slop rules for code | F12 | Fixtures for each pattern in product-scope.md F12 | P8-02 |
| P8-05 | Slop rules for tests | F12 | Deleted-test detection works across an edit batch | P8-02 |
| P8-06 | Slop rules for prose, shared with `tools/slop-lint` | F12 | One data file drives both | P8-02, P0-10 |
| P8-07 | Report on diff card; block-level findings stop commits in Auto | F12 | Agent receives findings and fixes them in a scripted test | P8-03..05, P4-05 |
| P8-08 | Language linter integration in the sandbox where available | F12 | Python linter findings merge into the report | P8-07, P5-06 |
| P8-09 | `/review` with a second model and review card | F12 | Review findings link to file and line | P8-07 |
| P8-10 | Quality settings and `[quality]` config overrides | F12 | Threshold change takes effect without restart | P8-07 |

Testing approach: fixture-per-rule with expected findings; performance test of a 20-file batch under 300 ms; precision check on 10 real open-source pull requests to keep false positives under 10% for warn and block levels.

## P9. Long runs, context, web, MCP

Goal: long tasks finish reliably and cheaply.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P9-01 | `AgentService` foreground service and run notification | F13 | 30-minute run finishes with the screen off (S3) | P2-06 |
| P9-02 | Approval notifications with actions | F5, F13 | Approve from the lock screen continues the turn | P9-01, P3-02 |
| P9-03 | Process-death recovery and resume | F13 | Killing the process mid-tool resumes correctly | P9-01 |
| P9-04 | Network pause and resume with backoff | F13 | Airplane mode for 2 minutes mid-turn, then resumes | P9-01 |
| P9-05 | Compaction, `/compact`, `/context` breakdown | F14 | Auto compaction at threshold; task continues correctly | P2-06 |
| P9-06 | Remote MCP client over Streamable HTTP | F16 | A public test server's tools work with approvals | P2-06 |
| P9-07 | `web_fetch` and provider-native `web_search` | F15 | Search hidden for providers without it | P2-06 |
| P9-08 | Budgets and pause; `/cost` screen with charts | F17 | Agent pauses at the limit; Continue resumes | P1-14 |
| P9-09 | OEM battery guidance screens | F13 | Shown before the first long run, with correct per-OEM text | P9-01 |
| P9-10 | Share sheet intake | F18 | Shared text starts a session in the chosen project | P1-13 |

Testing approach: device tests for background behavior on at least Samsung, Pixel, and one Xiaomi device; fault injection for network loss and process death; compaction tests with a scripted long session.

## P11. Skills, memory, and vault

Goal: the agent loads skills on demand, keeps small capped memory, and uses an Obsidian-compatible vault with a link map. Design is in architecture.md section 14.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P11-01 | `SKILL.md` parser and validator in `tether-skills` | F21 | Fixtures from the Agent Skills spec parse; names that are too long or do not match the folder are rejected | P0-02 |
| P11-02 | Skill discovery: bundled, user, and project locations, precedence, project trust prompt | F21 | A project skill loads only after trust; the precedence test passes | P11-01, P2-06 |
| P11-03 | Skill index in the prompt with a token budget; `skills_list` and `skill_view`; mid-session announcement | F21 | 100 skills fit the budget; adding a skill mid-session leaves the cached prefix unchanged | P11-02 |
| P11-04 | `skill_manage` with staged approval and size advisories | F21 | An agent-created skill appears as a diff; denying it writes nothing | P11-03, P3-02 |
| P11-05 | Skill install from a GitHub URL or zip through quarantine and a static scan | F21 | A fixture skill that tells the agent to send secrets elsewhere is flagged and blocked; a clean one installs after approval | P11-02 |
| P11-06 | Skills screen, `/skills`, enable and disable | F21 | List, view, disable, and approve flows work | P11-04 |
| P11-07 | Prune-only upkeep job | F21 | A skill unused for 14 days is marked stale and archived at 30 days; nothing is deleted | P11-02 |
| P11-08 | `MEMORY.md` and `USER.md` with caps and the `memory` tool | F22 | An over-cap write errors; a duplicate is skipped; injection and credential fixtures are rejected | P1-02 |
| P11-09 | Frozen memory snapshot in the system prompt | F22 | A mid-session write changes the file but not the prompt; the next session shows it | P11-08, P1-11 |
| P11-10 | FTS5 session search and `session_search` | F22 | A phrase from a 1,000-message session is found in under 100 ms on the reference device | P1-02 |
| P11-11 | Vault note model (frontmatter, wikilinks, headings) and the `vault_notes` and `vault_links` index, rebuilt from files | F23 | Delete the index and rebuild it: same results; links to missing notes are marked unresolved | P1-02 |
| P11-12 | Vault tools: search, read, write, append, links, orphans, map | F23 | Each tool passes contract tests; `vault_map` stays inside its token budget | P11-11 |
| P11-13 | Start-of-session injector, `index.md` and `log.md` upkeep, write checks | F23 | The slice stays under budget; a write without `description` is rejected | P11-12, P11-09 |
| P11-14 | Memory and vault screens: `/memory`, `/vault`, notes list, backlinks, list-style map, `/vault lint` | F22, F23 | A hand edit to a memory file shows in the next session; backlinks display | P11-13 |
| P11-15 | Vault export, import, and shared-folder sync through the platform layer | F23 | A note edited in Obsidian for Android appears in Tether and the reverse; conflicts keep both copies | P11-11 |
| P11-16 | Redaction and injection tests for memory, skills, and the vault (extends S7) | F19, F21, F22, F23 | A test with planted keys and planted instructions finds zero leaks and zero executed instructions | P11-04, P11-08, P11-12, P1-18 |

Testing approach: parser fixtures from the Agent Skills spec; property tests for the wikilink parser; a rebuild test for the index; prompt-cache tests that compare the prefix before and after a write; planted-secret and planted-instruction fixtures; sync tests with a fake shared folder.

## P12. Size and storage

Goal: a smaller install, and one Storage screen where the user sees what the app holds and can export, archive, back up, or permanently delete it. Decisions D51 and D52 in progress-tracker.md fix the choices.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P12-01 | Fix: the skills runtime opens the real database (`databases/tether.db`), not `db/tether.db` | F21 | A project-scope skill action reads trust from the real database through the given path; no `files/db` folder is created | P11-02 |
| P12-02 | Size report script `tools/apk-size.sh` and a CI size gate | F19 | CI prints the size table in the job summary; a test build that adds 5 MB fails the gate | P0-16 |
| P12-03 | Release `full` APK for arm64 only, plus a separate universal APK | F19 | `tether-full-v<version>.apk` is 30 MB or smaller; `tether-full-universal-v<version>.apk` holds both ABIs; both are signed and listed in `SHA256SUMS`; the Play AAB is unchanged | P12-02 |
| P12-04 | The updater picks its APK asset by device ABI | F19 | A test with fake ABI lists picks the right asset for arm64, x86_64 only, and both; the checksum comes from `SHA256SUMS` for the chosen file | P12-03, P1-20 |
| P12-05 | Spike: per-flavor native library packaging for `play` | F19 | A written decision with measured numbers: the saving, or why it is not possible | P12-03 |
| P12-06 | Core size profile: largest crates and grammar objects | F19 | The numbers are recorded in `development.md` | P12-02 |
| P12-07 | Optional grammars: Swift, C++, Ruby, PHP, and Bash behind Cargo features, off in the release default | F12 | The core library is at least 10 MB smaller; quality tests pass for every kept language and degrade cleanly for a dropped one | P8-01 |
| P12-08 | Storage screen: measure every folder, app size, and free space; category rows; rename Data to Storage | F2 | Every folder in the data map that exists shows a size; sizes load off the main thread; the screen is titled Storage | P12-01 |
| P12-09 | Clear caches: one action with a confirmation that names what goes | F2 | Space returns and the message shows the amount; the update cache clear asks first | P12-08 |
| P12-10 | Checkpoint blob cleanup after session and project delete | F9 | A session delete followed by cleanup leaves no unreferenced blob; shared blobs stay | P2-07 |
| P12-11 | Delete a project, with a typed confirmation and a Back up first link | F2 | A project, its sessions, and its blobs are gone; a running session blocks it; a kill mid-delete finishes at next start | P12-10, P12-08 |
| P12-12 | Remove Linux mode, remove a sandbox pack, prune old versions, trim kept downloads | F10 | Each action frees the measured space; projects and history are untouched | P12-08, P7-02 |
| P12-13 | Turn Android cloud backup off in v1 | F19 | The manifest and `mobile.md` agree; a test reads the manifest | none |
| P12-14 | Archive a project to a file, with Restore | F2 | A project round-trips with byte-identical files; the history stays | P12-11 |
| P12-15 | In-app backup: create | F2 | A backup of a seeded app opens and verifies; no key material is in the file | P12-13 |
| P12-16 | In-app backup: restore | F2 | A restore into a clean install brings back history and chosen projects; missing keys are listed | P12-15 |
| P12-17 | Delete all app data | F19 | After it, the app starts in onboarding with no files and no Keystore entries | P12-11 |
| P12-18 | Retention: Rewind data kept 30 days by default and adjustable; a history setting | F9 | A 31 day old checkpoint loses its blobs and is listed as unavailable; conversation-only rewind still works; the setting applies without a restart | P12-10 |
| P12-19 | Bound growth: offload large tool results to the blob store; trim `skills/.archive` by age | F2 | Database growth per session drops, with numbers recorded; archived skills older than the limit are removed | P12-10 |
| P12-20 | Fix the docs and tracker rows that disagree with the code (database path, logs, P2-01) | F2 | `architecture.md` and `progress-tracker.md` match the code | P12-01 |
| P12-21 | Optional passphrase encryption for backups | F2 | Plain and encrypted backups both round-trip; a wrong passphrase fails cleanly and changes nothing | P12-15 |

## P10. Release

Goal: v1.0 meets every success criterion and ships.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P10-01 | Onboarding flow | F20 | First PR in under 15 minutes in the usability test (S1) | P6-06 |
| P10-02 | Accessibility pass: TalkBack, font scale 200%, contrast, targets | n/a | Checklist in ui-rules.md fully passes | all UI tasks |
| P10-03 | Performance pass against every budget in architecture.md | n/a | All budgets met on the reference device | all |
| P10-04 | Benchmark suite run with two models | n/a | S2 met; results committed | P8-07 |
| P10-05 | Security review against architecture.md section 10 | n/a | Every control has a test or a documented manual check | all |
| P10-06 | Slop and smell sweep of the codebase and all strings | F12 | `slop-lint` and smell jobs pass with no suppressions added in P10 | all |
| P10-07 | Release pipeline: signing, both flavors, GitHub Release, Play internal track | n/a | Every merge to `main` that changes code publishes both signed artifacts and a GitHub Release (D34); with the `PLAY_SERVICE_ACCOUNT_JSON` secret set, the Play bundle also goes to the internal track | P0-09 |
| P10-08 | Play policy decision for Linux mode (Q1) | F10 | Decision recorded; `play` build matches it | P7-09 |
| P10-09 | Store listing, privacy policy, data safety form | n/a | Approved by Play review | P10-07 |
| P10-10 | Name and trademark check (Q6) | n/a | Decision recorded | n/a |

## P13. UX redesign

Goal: a Home that opens on the composer, a lean drawer, and one Sessions list, with the same header, menu, and create button on every list screen. The reference and the reasoning are in `docs/specs/ux-redesign-brief.md`. Steps R1 to R7 of the brief become tasks here as they start; R4 to R7 are not written yet.

| ID | Task | Feature | Done when | Depends on |
|---|---|---|---|---|
| P13-01 | Pin flag for sessions and projects in the core | F3 | Schema 0025 adds `pinned` to sessions and projects; `pin_session` and `pin_project` set it; a pin leaves activity times alone and works while a turn runs; the views carry `pinned`; the bindings are regenerated | P1-15 |
| P13-02 | Shared list parts (brief step R1): attention dot on the menu button, large title bar, selection top bar, popover menu, round create button, five icons | F19 | Each part has a registry row and is used by a screen in P13-03 or P13-04; `just check` passes | P0-12 |
| P13-03 | Lean drawer and the Sessions screen (brief step R2): Pinned and Recents, bottom row, Sessions with Needs you, Running, Earlier, filter, search, selection, pin and archive; Needs attention folds into it | F3 | The drawer lists Pinned and Recents with the project as the subtitle; a waiting session shows a dot on the menu button of Home, Projects, and Sessions; Sessions groups, filters, searches, pins, and archives; the Needs attention route opens Sessions | P13-01, P13-02 |
| P13-04 | Composer-first Home (brief step R3): the real composer, a project chip, a run-in chip; the dashboard cards leave Home | F3 | Home opens on the composer; Send creates a session in the chosen project through the existing start path and sends the typed message once in the real session screen; the Needs you strip and the Continue row show only when they have content | P13-03 |
| P13-05 | Strict GitHub URL parse and hostile zip tests for skill install (#207) | n/a | A URL with traversal, a wrong host, or a bad suffix is refused; a hostile zip entry is refused; each case has a test | P11-05 |
| P13-06 | `ci_run` progress reaches the transcript (#207) | n/a | `CiRunProgress` carries the session and tool call ids; progress stops after cancel; tests prove both | P6-02 |
| P13-07 | Cross-area S7 test and the hand-edit memory test (#114, #112) | n/a | One test with planted keys and planted instructions finds zero leaks and zero executed instructions across skills, memory, and the vault; a hand edit to a memory file shows in the next session | P11-14 |
| P13-08 | `/init` output passes the slop rules (#47) | n/a | A write to `TETHER.md` or `AGENTS.md` goes through the slop gate by resolved path; `./TETHER.md` and `sub/../TETHER.md` do not skip it; `docs/TETHER.md` is not gated | P3-11 |
| P13-09 | The task continues after auto compaction (#93) | n/a | After auto compaction the task, the recent exchanges, and the new message are kept; a failed compaction ends the turn with a typed error and keeps the history | P9-05 |
| P13-10 | Tests for the security review gaps the core can test (#119) | n/a | The FFI secrets adapter passes the reference as authenticated data; MCP secrets are redacted from logs and exports; knowledge, web, and MCP results are fenced; Bypass runs an MCP tool without a prompt; each remaining gap names a manual check | P10-05 |
| P13-11 | Database growth per session and benchmark tooling for the budgets (#261, #117) | n/a | A test records growth with and without offloading; `tools/bench-budgets.sh` prints one table of host budgets; the device-only budgets are listed in `docs/development.md` | P12-19 |
| P13-12 | Hostile archive, pack, limit, and cancel tests for Linux mode and the sandbox (#207) | n/a | A hostile archive entry cannot write outside the root; cancel kills the whole process group and a second command runs at once | P7-02 |
| P13-13 | Language linters run in the sandbox from the edit gate (#86) | n/a | A linter finding from a pack merges into the report within 50 findings and the changed range; a missing pack reports unavailable and never blocks an edit | P8-08 |
| P13-14 | Commit from the app with the agent's gates (#55) | n/a | `GitRuntime.commit_changes` runs the same identity, staging, and gate steps as the agent commit tool; a blocking finding stops it | P4-08 |
| P13-15 | Write one quality threshold of a project and report whether the gate is on (#88) | n/a | `set_project_threshold` edits one line, keeps comments and line endings, validates 1 to 10,000, and refuses a linked config path; `effective_quality` reports `enabled` | P8-10 |
| P13-16 | The Python runtime pack comes from a zip with its standard library mounted (#57) | n/a | `pins.json` accepts a zip pin with mounts; the download checks the hash and refuses hostile entries; the manifest lists the mounts | P5-02 |
| P13-17 | `Connector` traits, pairing, router, and the linked-chats table (#125) | n/a | Tests prove the pure security rules (1, 2, 7, 9) and every command in `docs/specs/connectors.md` | P13-16 |
| P13-18 | The Telegram client (#125) | n/a | A fake HTTP layer proves poll parsing, send, ack, error mapping, no token in any error text, and HTTPS only | P13-17 |
| P13-19 | `ConnectorRuntime` for the app (#125) | n/a | `poll_once`, pairing, status, and outbound formatting with redaction pass without the network | P13-18 |
| P13-20 | Connector screens and service (#125) | n/a | Settings, Connectors, Telegram work against a fake runtime; a foreground service runs the poll loop; a live bot check is listed as a device check | P13-19 |
| P13-21 | A read-only exploration sub-agent (#126) | n/a | The parent starts one sub-agent with a read-only tool set and a token budget, and gets back its summary only | P13-09 |
| P13-22 | Review and fix of the work in P13-05 to P13-16 | n/a | Each finding of the review is fixed with a test: commit order, linked config paths, instruction paths, one list of key prefixes, one compaction cut, process group kill | P13-15 |
| P13-23 | The Discord client (#127) | n/a | A fake HTTP layer and a fake WebSocket prove Hello, Identify, heartbeat, Resume, each fatal close code, event mapping, bot messages dropped, the output rules in `docs/specs/discord.md` section 3, and no token in any error text | P13-18 |
| P13-24 | `ConnectorRuntime` for Discord (#127) | n/a | `discord_*` methods and `poll_once` pass without the network, including a fatal-close error | P13-19, P13-23 |
| P13-25 | Discord screens and the shared service (#127) | n/a | Settings, Connectors, Discord work against a fake runtime; the service runs one loop per configured connector; a live bot check is listed as a device check | P13-20, P13-24 |
| P13-26 | The Google client (#129) | n/a | A fake HTTP layer proves the device flow (pending, slow down, denied, expired, success), refresh before expiry, each REST call's request shape, the host list, the id check, and no token in any error text | P13-18 |
| P13-27 | Google tools and runtime (#129) | n/a | Six tools (`drive_list`, `drive_read`, `drive_create`, `drive_update`, `sheets_read`, `sheets_write`) show their exact target, block writes in Plan mode, mark output as untrusted, cut it, and refuse a secret in a write; `GoogleRuntime` passes without the network | P13-26 |
| P13-28 | Google screen (#129) | n/a | Settings, Connectors, Google work against a fake runtime; a live account check is listed as a device check | P13-27 |
| P13-29 | Website, legal pages, and Google console pages (#282) | n/a | `node tools/site/build.ts` builds a landing page, download, security, connectors, Google Workspace, privacy policy, terms, docs, and 404 pages with six layout breakpoints; the build fails on a broken link, a missing title or description, placeholder text in a legal page, or a missing Limited Use statement on the privacy and Google pages; `docs/store/google-console.md` lists the console values and the custom domain steps | P13-27 |
| P13-30 | UI enhancements and Chat sessions (`docs/specs/chat-and-project-sessions.md`) | n/a | Every composer is one line with no chips; mode and model change from the session menu; bottom sheets open at half height and drag to full; Home starts a chat with no project; a chat has file, explore, question, web, and memory and skill tools and none that run commands, use Git, GitHub, CI, MCP, or Google; a chat moves into a project and keeps its files; the drawer's New session starts a project session; Storage, Projects, and pickers never show the chat workspace; backup and restore keep chats | P13-29 |
| P13-31 | Agent-made artifacts (`docs/specs/agent-artifacts.md`) | n/a | The agent creates and updates a Document, Web page, Image, Code file, and Table in a chat and in a project session; each shows a card and opens in a viewer with Preview, Source, Versions, Copy, Export, and Edit; a hand edit and an agent update never overwrite each other; Create and Templates are hidden and older artifacts still open in their editors | P13-30 |
| P13-32 | Search everything (`docs/specs/global-search.md`) | n/a | One Search screen, opened from the drawer and Home, finds sessions and chats (titles and message text, word starts), projects, files (names and text lines), artifacts, notes, skills, schedules, and every settings row, About, and Help entry; results are grouped with filter chips and a tap opens the right screen; one slow or failing source does not hide the others; recent searches are saved on a tap or Enter, reused, removed one by one, and cleared; a unit test fails when a settings route has no index entry | P13-31 |
| P13-33 | Clean empty chat and session screens (`docs/specs/greetings.md`) | n/a | The Continue row and the "Loaded for this session" card are gone from Home and from the empty transcript of a new session; a session's menu has What is loaded, which opens the Context screen; the dead card, its gateway, and its strings are removed. Empty chat, project, and Artifacts screens show one greeting (mood, not time of day; the profile name in about half; a new line each day and each launch) and four suggestion chips; a tap fills the composer and sends nothing; the empty lists (Sessions, Projects, Scheduled tasks, Skills, Memory, MCP servers, Runs, Usage and cost) show a greeting of their own with their hint and no chips; a unit test checks the lines (80 or more, one placeholder per named line, no em-dash, emoji, or time-of-day word) | P13-32 |
| P13-34 | Update prompt: a dialog when a newer release is known (`UpdatePromptDialog`, with the new `TetherDialog` and `ReleaseNotes`) | F19 | When a newer release is known, a dialog opens once per version over any screen except the lock screen and the first-run flow. It shows the version, the size, and the notes as Markdown (headings, lists, bold, code, and links; a pull request URL shows as #12, a compare URL as its range, and @name links to the profile). The one primary button is Download update, Install, or Open settings, and a failure shows a banner. Not now closes it for that version and the app remembers; the Cancel button stops a running download. A unit test checks every step, the dismissal across launches, and the notes conversion | P1-20 |
| P13-35 | Drawer: pencil with an edit sheet, and Recents that always shows | n/a | The drawer header has a pencil icon that opens a bottom sheet with the Edit drawer switches and Restore defaults, and a change shows in the drawer behind the sheet at once; the Recents heading shows while Recent sessions is on, with "No recent chats or sessions" when there are none; the sheet and Settings, Edit drawer use one shared list of switches | N2-04 |
| P13-36 | Slides for artifacts, and agent fixes found while testing (`docs/specs/agent-artifacts.md` section 10) | D96 | The agent makes a deck with `artifact_create` and format `slides`, and the viewer shows it as slide cards; a deck exports as Markdown; one tool call may carry up to 256 KiB; a provider prefix such as `google:` on a tool name is read as the plain tool; a `language` sent with a page or document is ignored; a web page in the viewer fills the view, so `100vh` and `height: 100%` work; the agent is not told about export types that do not exist yet; an old Slides artifact still opens in its editor | P13-31 |
| P13-37 | Word, PowerPoint, Excel, and PDF export for artifacts (`docs/specs/agent-artifacts.md` section 10.4 and 10.5) | D96 | Export gives `.docx` for a document, `.pptx` for a deck, `.xlsx` for a table, and a PDF for a document and a deck; each file opens in Word, PowerPoint, Excel, the Google apps, and LibreOffice; the tool and environment text tell the agent about these exports, and an engine test asserts the phrases | P13-36 |
| P13-38 | Update sheet: a bottom sheet replaces the update dialog, the download runs in the background, and the update check runs at launch and on each return to the app (`UpdateSheet`) | F19 | When a newer release is known, a sheet opens once per version; Update starts a download that does not block the app; the sheet closes when Update is tapped and opens again at Restart and Later or at a failure; a failed check is not recorded, and a version found by an earlier launch opens the sheet at the next launch; unit tests cover each rule | P13-34 |
| P13-39 | Run results in notifications: a glimpse of the result, and a tap opens the run (`TurnFinishedNotices`, schedule run notice) | n/a | A finished turn or schedule run posts a notice with the title, a collapsed glimpse of the last reply, and an expanded version of up to 6 lines; a tap opens the session, or the task when no session exists; the lock screen shows no result text; the notice of a finished turn clears when its session opens; a Notifications switch turns the result text off; an App updates notice tells the person that Tether is updated after the system installer closes the app; unit tests cover the text rules | P13-37 |
| P13-40 | Agent can add MCP servers, with an approval card (`mcp_add_server` tool) | n/a (needs a new decision; changes "Servers added only by the user") | In a session the person asks the agent to add an MCP server; the agent calls the tool; an approval card shows the exact URL or command line, in every mode including Bypass; after approval the server is added, tested, enabled, and its tools are usable; secrets never enter the chat; a tool result that asks for a server cannot add one alone; unit tests cover each rule | P7-08 |
| P13-41 | Edit saved MCP servers, API keys for agent-added servers, and Settings config import | n/a (extends D97; see D99) | A saved server can be edited in Settings and by the agent (`mcp_update_server`, with the same approval card); the agent adds a server that needs a key by naming the header or variable and the person pastes only the key on the card, which shows the host that receives it; a key can sit in the URL as a placeholder; Settings can import a pasted config with keys going straight to the secret store; adding a server with a header from Settings works; each rule has a test | P13-40 |
| P13-42 | MCP import hardening: keys in URL paths and fragments, unusable placeholders | n/a (extends D99) | An imported URL path segment that starts with a known credential prefix becomes a URL secret placeholder; a key in a URL fragment is dropped with a problem note; a `${...}` placeholder that Tether cannot fill (header value, environment value, argument, command) blocks the import of that server with a message; each rule has a test | P13-41 |
| P13-43 | MCP protocol era cache | n/a (extends D100) | After a server is reached with the 2026-07-28 form, the next connect to the same URL in the same app run skips the old handshake; a cached server that refuses the new form with 400, 404, 405, 415, or 422 is retried once through the full flow and dropped from the cache; 401, 403, 429, 5xx, timeout, and cancel never drop it or probe; each rule has a test | P13-41 |
| P13-44 | MCP legacy HTTP+SSE transport | D101 | A server that offers only the old HTTP+SSE transport can be added, tested, and used; SSE is tried last after both Streamable HTTP forms fail with 400, 404, or 405; the `endpoint` event must be an https URL on the origin of the saved URL or nothing is sent; the stream stops when the session closes; each rule has a test | P13-41 |
| P13-45 | MCP OAuth sign-in (`docs/specs/mcp-oauth.md`) | D102 | A server that answers 401 with a Bearer challenge shows Needs sign in; the person taps Sign in and signs in on the server's login page in the browser; the sign-in returns through a loopback redirect; Tether discovers the login service, registers itself or takes a pasted client ID, uses PKCE S256 and the `resource` parameter, stores and refreshes the tokens in the secret store, and sends the token only to the saved server's origin; Sign out removes them; the agent never starts a sign-in; each rule has a test | P13-44 |
| P13-46 | Drawer: one Sessions header, and the Sessions button starts a chat | D81 | The drawer has no Sessions row; a Sessions header over the recent sessions opens the Sessions screen, shows how many sessions need the person, and stays when the lists are hidden; the Sessions screen's round button opens Home as an empty chat and never asks for a project; each rule has a test or a run | none |
| P13-47 | Delete all app data can delete project folders outside the app, and Storage says what an uninstall keeps | D52 | Storage shows a note of what an uninstall keeps; when projects keep files outside the app, the Delete all sheet lists them with a switch, off by default; a chosen folder goes through the project delete before the app data; a folder that cannot be deleted stops the reset before the app data is touched; each rule has a test | none |

## After v1

| ID | Task | Release |
|---|---|---|
| N1-01 | Telegram connector on the `Connector` trait | v1.1 |
| N1-02 | Sub-agents for read-only exploration | v1.1 |
| N2-01 | Discord connector | v1.2 |
| N2-02 | On-phone scheduled tasks, including runs on battery and an enable switch | v1.2 |
| N2-03 | Artifacts: editable Docs, Slides, Sheets, Design, and Data | v1.2 |
| N2-04 | Drawer visibility controls for optional destinations and session sections | v1.2 |
| N3-01 | Google Workspace connector: Drive, Sheets, Docs | v1.3 |
| N4-01 | GitLab | v1.4 |
| N5-01 | iOS app (see mobile.md) | v2.0 |

### Artifacts and scheduled tasks implementation

| Issue | Work | Depends on |
|---|---|---|
| #231 | Artifact model, private storage, revisions, export, and UniFFI | None |
| #232 | Android library and create flow | #231 |
| #233–#237 | Docs, Slides, Sheets, Design, and Data editors with portable exports | #231, #232 |
| #238 | Ten artifact templates | #233–#237 |
| #128 | Durable recurrence, on-phone triggers, foreground runs, and recovery | Session actor and permissions |
| #239 | Scheduled task list, editor, enable switch, and run history | #128 |
| #240 | Ten disabled schedule templates | #128, #239 |
| #241 | Drawer visibility controls | #232, #239 |

Scheduled tasks never require charging. A run on battery can be delayed by Android; the actual delay and result are saved in run history.
