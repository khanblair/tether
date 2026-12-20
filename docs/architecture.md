# Architecture

Status: draft 0.1, 18 Nov 2026.

## 1. System diagram

```
┌──────────────────────────── Android device ─────────────────────────────┐
│                                                                          │
│  ┌──────────────── Tether app process ───────────────────────────────┐   │
│  │                                                                    │   │
│  │  Kotlin / Jetpack Compose                                          │   │
│  │  ┌───────────┐ ┌───────────┐ ┌───────────┐ ┌───────────────────┐   │   │
│  │  │ feature-* │ │designsys. │ │  service  │ │ platform adapters │   │   │
│  │  │ screens + │ │ tokens +  │ │ foreground│ │ Keystore, speech, │   │   │
│  │  │ViewModels │ │components │ │ + notifs  │ │ files, biometric  │   │   │
│  │  └─────┬─────┘ └───────────┘ └─────┬─────┘ └─────────┬─────────┘   │   │
│  │        │       core-bridge (UniFFI generated + Flow wrappers)      │   │
│  │  ══════╪═══════════════════════════╪═════════════════╪═══════════  │   │
│  │        ▼             libtether_core.so (Rust, tokio)  ▲             │   │
│  │  ┌────────────────────────────────────────────────────┴─────────┐  │   │
│  │  │ ffi → engine (sessions, turn loop, router, permissions)      │  │   │
│  │  │   providers   tools   workspace   vcs   quality   store      │  │   │
│  │  │   sandbox (Wasmtime)   linux (PRoot runner)   ci   mcp       │  │   │
│  │  │   skills   memory (notes, vault)   connectors   secrets      │  │   │
│  │  └──────┬───────────────────────┬───────────────────┬───────────┘  │   │
│  └─────────┼───────────────────────┼───────────────────┼──────────────┘   │
│            │ in-process WASM       │ child processes   │ HTTPS            │
│            ▼                       ▼                   │                  │
│   sandbox instances        libproot.so → Alpine rootfs │                  │
│   (/workspace mounted)     (/workspace bind-mounted)   │                  │
│                                                        │                  │
│   App private storage: workspaces/, databases/, blobs/, memory/, skills/  │
└────────────────────────────────────────────────────────┼──────────────────┘
                                                         ▼
          Anthropic · OpenAI · Gemini · DeepSeek · OpenRouter · GitHub (API, git, Actions)
          MCP servers · Tether release manifests (static files on GitHub Releases)
```

There is no Tether backend. Every outbound call leaves from the Rust core.

## 2. Processes and threads

| Unit | What runs there | Lifetime |
|---|---|---|
| Main app process | Compose UI, ViewModels, the Rust core, sandbox instances | Android-managed; kept alive during runs by the foreground service |
| `AgentService` (same process) | Foreground service of type `dataSync`/`specialUse` that holds the process during turns, owns the run notification | Starts with a turn, stops 30 s after the last turn ends |
| Tokio runtime | One multi-thread runtime inside the core, worker count = min(4, CPU cores) | Created on first core call, lives with the process |
| Blocking pool | File I/O, git operations, tree-sitter parsing, Wasmtime compilation | Tokio blocking threads, capped at 8 |
| Sandbox instance | One Wasmtime store per `run`, on a blocking thread, with epoch-based interruption | One command |
| Linux mode child | `libproot.so` process launched with its required loader from `nativeLibraryDir`, then the command inside Alpine | One command or one interactive shell |

Why one process: the core holds session state in memory and SQLite; splitting it across processes adds IPC for no benefit. Crash isolation for user code comes from Wasmtime (traps do not crash the host) and from Linux mode running in child processes.

## 3. Modules and ownership

### Rust core (`core/crates/`)

| Crate | Owns | Depends on |
|---|---|---|
| `tether-types` | Shared types: messages, tool calls, events, IDs, errors | none |
| `tether-ffi` | The UniFFI surface: exported functions, callback interfaces, type mapping | `tether-engine` |
| `tether-engine` | Sessions, the turn loop, permission checks, executor router, compaction, checkpoints, and guarded Git/GitHub agent tools | most crates below |
| `tether-providers` | One adapter per provider, streaming parsers, model catalog, usage and price math | `tether-types` |
| `tether-tools` | Tool definitions, JSON schemas, argument validation, result formatting | `tether-workspace`, `tether-vcs` |
| `tether-workspace` | PathGuard and a basic file index, glob, and text search; full ignore semantics, file ops, and watcher follow | none |
| `tether-vcs` | Git through gitoxide: clone, status, diff, commit, branch, push; P4-01 adds the GitHub device-flow core; P4-02 validates personal access tokens through `/user` and reports available scopes | `tether-types`, `tether-secrets` |
| `tether-sandbox` | Wasmtime engine, runtime packs, WASI setup, limits; P5-01 adds a process engine and in-memory module cache; P5-04 adds a fixed guest environment and output stream contract, with the actual WASI mount still pending; P5-05 adds the output cap and epoch setting, with store wiring pending | `tether-types` |
| `tether-linux` | Root filesystem manager, PRoot command builder, process I/O | `tether-types` |
| `tether-ci` | GitHub Actions: workflow file, dispatch, polling, log fetch, failure parsing | `tether-connectors` |
| `tether-quality` | Tree-sitter parsing, smell rules, slop rules, report building | `tether-types` |
| `tether-store` | SQLite schema, migrations, queries, blob store | `tether-types` |
| `tether-connectors` | `Connector` trait; GitHub implementation; later Telegram, Discord, Google | `tether-types` |
| `tether-mcp` | MCP client: Streamable HTTP transport, legacy HTTP+SSE transport, stdio transport through Linux mode | `tether-types` |
| `tether-secrets` | Secret references; asks the platform to wrap and unwrap through a callback | `tether-types` |
| `tether-skills` | `SKILL.md` parsing, discovery, on-demand loading, agent-authored skills, install, prune-only upkeep (section 14) | `tether-types` |
| `tether-memory` | Capped agent and user notes, session search, the Obsidian-compatible vault and its link map (section 14) | `tether-types`, `tether-store` |

Rule: only `tether-engine` coordinates other crates. Leaf crates never call each other except where the table lists the dependency.

Status: `tether-types`, `tether-engine`, `tether-ffi`, `tether-store`, `tether-secrets`, and `tether-providers` contain code. The other crates are empty libraries that hold their place in the workspace (see project-structure.md, Present now). P1-11 adds a plain text session actor. P1-15 adds store queries for sessions by project, title, and saved non-rewound text, plus rename. Each actor owns one store connection and serializes its turns on a Tokio channel. It saves the user message before the request and saves each reply batch before emitting it. The app calls `recover_interrupted_sessions` once at process start, which marks any active session `Interrupted`; building a `SessionRuntime` does not change saved status. The transcript, including any saved partial reply, remains readable. `SessionRuntime` exposes create, load, list, transcript, open, send, and interrupt through UniFFI. It also reads the first model id in a provider's saved catalog. `ProjectRuntime` creates, lists, and loads projects, reports the private default and saved new-project roots, and validates a new root before saving it. Each project keeps an optional absolute root, so changing the saved root does not move existing projects. Project creation adds the database row and workspace directory, and removes the row if directory creation fails. The P1-22 Android screens follow.

`tether-tools` (P2-04, P2-05): `ReadTools` uses the workspace path guard for UTF-8 file reads, direct directory lists, and indexed glob and regex grep. File reads stop at 1 MiB; results stop at 1,000 entries. The engine registers these read tools. `EditTools` uses the same guard for write, exact edit, multi-edit, move, and delete. Multi-edit stages replacements in memory and writes once after every exact match succeeds. Temporary files keep text replacement atomic.

`tether-engine` (P2-06) has a `ToolLoop` that sends file tool schemas, assembles bounded streamed call arguments, validates argument shapes, asks the caller for approval before mutations, dispatches guarded read and edit tools, truncates large results, and repeats provider responses up to 60 exchanges per turn. A scripted fixture drives five calls before a final answer. The session actor persists assistant and tool messages, streams saved text and thinking to the UI, records usage after each completed response, and captures prior file bytes before approved edits. Android opens a tool-enabled actor for a saved project workspace. It shows each tool's target, but denies all mutations until the later approval UI can show and acknowledge the target before work starts. Full JSON Schema validation remains pending.

`tether-secrets` (P1-03): `SecretStore` keeps one file per secret and asks the platform to wrap and unwrap through the `SecretsPlatform` callback, which takes the secret's reference as a second argument and must bind it as authenticated data. The core never holds an encryption key. `Secret` wipes its bytes when dropped and never prints. Writes go to a temporary file with mode 0600 that only that call uses, and are renamed over the target, so a crash leaves the old file or the new one, and two writers to one reference never share a file (the last rename wins). `SecretVault` is the UniFFI face: Kotlin calls `put`, `reveal` (after a biometric check), `has`, and `delete`. Providers will read keys inside the core, not through the vault. The vault is its own object until the engine owns the store; the `init` call in section 8 takes it over then. On Android, `KeystoreSecretsPlatform` in `core-bridge` uses an AES-256-GCM key in the Keystore (StrongBox when available) that needs no user authentication. A process-wide lock guards creating that key, so two platform instances cannot each create one and make the first unreadable.

`tether-providers` (P1-04) holds the provider contract. `ChatProvider::stream_chat(request, events, cancel)` streams one response into a channel as `StreamEvent` values (`TextDelta`, `ThinkingDelta`, `ToolCallStarted`, `ToolCallArgsDelta`, `ToolCallFinished`, `Usage`, `Finished`). `Usage` events carry running totals for the response, with cache read and write tokens kept apart. The last event of a successful stream is always `Finished`. An adapter stops when `cancel` fires or the receiver is dropped, and never retries; the engine retries when the converted `CoreError` is retryable. `ChatRequest` puts the system prompt and tools first so adapters can cache them. `ProviderError` converts to `CoreError`. `SseParser` turns byte chunks into events, follows the WHATWG rules, and drops a line over 1 MiB and an event over 8 MiB.

The Anthropic adapter (P1-05, `tether-providers/src/anthropic/`) posts to `/v1/messages` with `stream: true`. It marks the system block and the last tool with `cache_control`, maps `message_start`, `content_block_*`, `message_delta`, `message_stop`, and `error` events to `StreamEvent` values (unknown event types are ignored), and maps HTTP statuses to `ProviderError` (401 and 403 to `Auth`, 429 to `RateLimited` with `retry-after`, 400, 404, 413, and 422 to `InvalidRequest`, anything else to `Server`). Rewound messages, system notes, and thinking parts are not sent. A request that answers tool calls is sent without `thinking`, because Anthropic wants the signed thinking blocks of the last assistant turn back and Tether does not store the signatures yet. The key is sent in a sensitive header and never appears in `Debug` output or an error. Every provider sends through the client from `http_client()`: HTTPS only, no redirects, a 10 s connect timeout, and a 120 s read timeout.

The adapters share `tether-providers/src/transport.rs`: it sends the request, maps HTTP statuses to `ProviderError`, reads the event stream through `SseParser`, and stops at once when the caller cancels or drops the receiver. An adapter supplies a `StreamMapper` (its events to `StreamEvent` values) and an `ErrorStyle` (how it words errors, and any status it reuses for several failures).

The model catalog (P1-09) uses a bounded JSON GET through the same transport. `ModelCatalog::list_models` returns context limits and tool, image, and reasoning support for the five providers. It lists chat models only: OpenAI and Gemini drop image, speech, and embedding models by id, and OpenRouter drops models with no text output, so the first model a new session takes is never one of those. It keeps provider order and fills missing details and prices from bundled tables; OpenRouter returns its own prices. The store replaces a provider's cached list in one transaction, including an empty list, and records the fetch time separately. A cached list is fresh for 24 hours. Cost math uses cache read and write prices when present, and the input price otherwise.

The OpenAI adapter (P1-06, `tether-providers/src/openai/`) posts to `/v1/responses` with `stream: true` and `store: false`, so OpenAI does not keep the response for later retrieval. That flag does not turn off OpenAI's own abuse-monitoring retention, which can last up to 30 days on a default account; only account-level Zero Data Retention does, and the adapter cannot set it. With a reasoning effort it also asks for a reasoning summary (`summary: "auto"`), because OpenAI sends summary deltas only on request; `OpenAiConfig::reasoning_summary` turns that off for an organization that is not cleared to receive summaries. The system prompt goes in `instructions`, messages become a flat list of input items, and a tool call is a `function_call` item without an `id`, because an `id` makes OpenAI demand the reasoning item Tether does not store. OpenAI caches the stable prefix on its own, so there are no cache markers. It maps `response.output_text.delta`, reasoning summary deltas, function call argument deltas, `response.completed`, `response.incomplete`, `response.failed`, and `error` events, and ignores unknown types. Cached input tokens are split out of the input count. A 429 with the code `insufficient_quota` is `Auth`, because a billing problem is not retryable.

The Gemini adapter (P1-07, `tether-providers/src/gemini/`) posts to `/v1beta/models/<model>:streamGenerateContent?alt=sse`. The key goes only in the `x-goog-api-key` header, never in the URL, and a model id with any character other than letters, digits, `.`, `-`, and `_` is rejected so it cannot change the path. Tool schemas go in `parametersJsonSchema`, which takes full JSON Schema (`additionalProperties` and the like); the older `parameters` field accepts only Google's restricted schema and would fail with a 400. Messages become `contents` with the roles `user` and `model`, and a tool result finds its function name from the earlier call with the same id. Each stream chunk is a full response: function calls arrive whole and become a started, arguments, and finished event, and a call that has no `id` gets one built from the current time, a process-wide counter, and its position in the response (`gemini_<ms>_<n>_<i>`), so ids stay unique across responses and restarts; parts marked `thought` become thinking deltas; usage counts thinking tokens as output and splits out cached tokens. There is no end event, so the stream is finished by a `finishReason` (the placeholder `FINISH_REASON_UNSPECIFIED` does not count) or a blocked prompt. HTTP 400 with "API key not valid" is `Auth`. Google does not document a way to skip thought signatures, and Tether does not store them, so a tool loop on a model that requires them may fail until reasoning replay is built (see the tracker notes).

The OpenAI-compatible adapter (P1-08, `tether-providers/src/openai_compat/`) speaks Chat Completions and serves DeepSeek, OpenRouter, and any other compatible server through three settings: `OpenAiCompatConfig::deepseek`, `::openrouter`, and `::custom`, each with a `Dialect`. It posts to `{base_url}/chat/completions` with `Authorization: Bearer`, `stream: true`, and `stream_options.include_usage`. A message with several tool results becomes one `tool` message per result. An extra header cannot replace `Authorization`. The dialect decides the reasoning field (`reasoning_effort` for plain servers and DeepSeek, `reasoning: {effort}` for OpenRouter), which cache field counts (`prompt_cache_hit_tokens` for DeepSeek, `prompt_tokens_details.cached_tokens` otherwise), and whether OpenRouter is asked for usage. The stream ends with `[DONE]`, and a body that ends before it is malformed. Tool calls assemble by `index`; a call without an id gets one built from a per-response prefix. `reasoning_content` (DeepSeek) and `reasoning` (OpenRouter) become thinking deltas. HTTP 402 (no balance or credits) is `Auth`, because it is not retryable. OpenRouter sends mid-stream errors as an `error` object in a chunk. For DeepSeek, an assistant message in history that has thinking text is sent back with `reasoning_content` whenever the request carries tools, because DeepSeek answers HTTP 400 without it (the text is plain, so unlike Anthropic and Gemini signatures it can be replayed). OpenRouter cache writes (`prompt_tokens_details.cache_write_tokens`) are counted apart from ordinary input, and `delta.refusal` is forwarded as text. A `null` where the adapter expects a count, an object, or a list is read as empty, because some servers send `null` for fields that are normally absent.

Images and native web search (P1-16, P9-07) are request options in `tether-providers/src/request.rs`: `ChatRequestOptions` carries the image bytes, the model's image flag, and a `native_web_search` flag. The session actor sends the three newest images in a request and replaces older ones with `[image omitted to save context]` (`session/turn_attachments.rs`). When the selected model cannot read images, every image in the request becomes `[image omitted: this model cannot read images]`. The saved messages keep their image references, so switching back to an image model shows them again. Native search needs the session switch (`sessions.web_search`, migration 0021) and a model that supports it (`supports_native_web_search`). The OpenAI adapter sends a `web_search` tool, the Gemini adapter sends `google_search`, and OpenRouter gets `openrouter:web_search`. Citations arrive as `StreamEvent::Citations` and are saved as a `citations` message part (migration 0022).

Stdio MCP servers (P7-08) run as child processes inside Linux mode. `ProotStdioLauncher` (`tether-ffi/src/mcp_stdio.rs`) builds the PRoot command through `tether-linux` with the project's network policy. `stdio_session.rs` in `tether-mcp` writes requests to the server's stdin and reads lines from its stdout. Migration 0023 stores `transport`, `command`, and `args_json` on `mcp_servers`, and each environment name with a secret reference in `mcp_server_env`.

The client speaks MCP 2025-06-18 first (it also accepts 2025-03-26): an `initialize` request, an `Mcp-Session-Id`, and `notifications/initialized`. The 2026-07-28 revision removes that handshake and sessions, and a server that supports only the new revision rejects the old form (D100). So when a server refuses `initialize` (HTTP 400, 404, 405, 415, or 422, or a JSON-RPC error reply, or a reply without a version), `modern.rs` and `modern_stdio.rs` send one `server/discover` request, or read the supported versions from the error if it names them. If the server lists 2026-07-28, the session switches to the new form: every request carries `_meta` (protocol version, client info, capabilities), HTTP adds `Mcp-Method` and, for a tool call, `Mcp-Name`, and there is no session id, no `notifications/initialized`, and no DELETE. On stdio a cancelled request writes `notifications/cancelled`. A result of type `input_required` fails with a fixed text, because Tether has no way to ask the server's question. A 401, 403, 429, 5xx, timeout, cancel, or exited process never probes, and a server that lists only newer versions fails with the fixed text "the server needs a newer MCP protocol version than Tether supports". The probe is invisible when it fails: the first error comes back. Every request in the new form, and the connect step of both forms (the process launch and `initialize` on stdio), has the same time limit as the old form, so a server that never answers ends as a timeout, and a late line from a timed-out stdio request is discarded. A server that was reached in the new form is remembered in memory for the rest of the app run, keyed by its saved URL without the query and fragment (`era_cache.rs`, at most 256 keys, nothing secret in the key), so the next connect skips the old `initialize`. If a cached server answers a request with 400, 404, 405, 415, or 422, the entry is dropped, the full flow runs once, and the request is retried once. A 401, 403, 429, 5xx, timeout, or cancel never drops the entry. After an app restart the first connect pays the one extra request again.

A server that offers only the old HTTP+SSE transport (2024-11-05) connects as the last fallback (D101). When the old `initialize` and the 2026-07-28 probe both fail with 400, 404, or 405, `sse_session.rs` wraps the transport in `SseTransport` (`sse_transport.rs` and `sse_transport/reader.rs`) and runs the old `initialize` again. The wrapper opens `GET <url>` with `Accept: text/event-stream` and waits for the `endpoint` event. It then POSTs every request to that address with the caller's headers, and returns the matching `message` event from the stream as the reply (matched by JSON id, at most 64 waiting requests, the session time limit on each wait). The address must be https, on the host and port of the saved URL, with no user name or password. Otherwise nothing is sent. A 401, 403, 415, 422, 429, 5xx, timeout, cancel, or network error never starts SSE. If the SSE attempt fails too, the first error comes back. Closing the session, or dropping it, stops the stream. An SSE session is never written to the era cache.

A server can ask for OAuth sign-in (D102, `docs/specs/mcp-oauth.md`). When a server with no saved header or URL key answers 401 with a Bearer challenge (or 403 with `insufficient_scope`), `tether-mcp` returns `McpError::AuthRequired` and the manager sets the status to `NeedsSignIn`. The person taps Sign in in Settings. `OAuthFlow` (`tether-mcp/src/oauth/flow.rs`) reads the protected resource metadata (RFC 9728) and the login service metadata (RFC 8414 or OpenID), requires PKCE S256 and an exact issuer match, registers a client with dynamic registration (RFC 7591) or uses a client ID the person pasted, and binds a listener on `127.0.0.1` with a random port (`listener.rs`). The app opens the authorization URL in the system browser. The listener takes the one redirect that has the right path, host, and `state`, answers with a fixed page, and closes. The core then checks `iss` (RFC 9207), exchanges the code with the PKCE verifier and the `resource` parameter, and saves one credential record in the secret store (`mcp-oauth-<server id>`, written by `tether-ffi/src/mcp_oauth_store.rs`). The record is bound to the resource: `StoredBearer` refreshes the access token one request at a time, saves a new refresh token before it hands out the new access token, and `OAuthTransport` adds `Authorization: Bearer` only to requests for the same origin as the saved URL and never over a header the config already sets. After a 401 with a Bearer challenge it refreshes once and sends the request once more. The agent never starts a sign-in: its add and update tools keep the server saved and tell the person to open Settings. Removing a server, or editing its URL to another origin, deletes the record.

Each project session builds its own `McpManager` (`tether-ffi/src/sessions/mcp_wiring.rs`). Its stdio launcher is always the Linux one, so a saved stdio server never runs as a plain host process: without Linux mode it fails with the setup marker. The launcher reads the project's network setting at every launch. At session open a background task fills the tool list of each enabled HTTP server (15 seconds each), and the manager shuts down with the session. The tool loop reads the tool specifications on every exchange, and `ToolHandler::serves` lets the MCP handler route a `mcp__` tool that appeared after the session opened, so a server just added is usable in the next exchange. Settings keeps its own manager (`McpRuntime`).

The agent adds a server with `mcp_add_server` (`tether-engine/src/tool_loop/mcp_tools/add.rs`), changes a saved one with `mcp_update_server` (`update.rs`), and lists servers with `mcp_list_servers`. The add tool takes a name and one of `url` or `command`. A URL may hold `${NAME}` placeholders. `secret_headers` names each header and its scheme prefix, for example `Authorization` and `Bearer `. A local command takes `args` and `env_names`. The agent sends names only, never a key. Its tool description tells it to read the server's official docs for the exact header or variable, to prefer a header or variable over a key in the URL, and to refuse OAuth-only and legacy SSE-only servers. Both tools have the `McpAdd` effect: Plan blocks them, and every other mode asks, including Bypass, with no rule able to allow them. The approval card has the address on the first line, then one `secret NAME | detail` line for each key (a local command keeps the old `NAME=<secret>` form). Android opens a sheet with one hidden field per key and the host that receives the keys. The values go to `SessionRuntime::stage_mcp_env`, are held in memory for one call (at most 8 calls, 10 minutes), and are read once. They are written to the secret store as `mcp-<id>-<h|e|u>-<generation>-<index>`. A header value is the prefix plus the typed key. A key in the URL is saved as a `${NAME}` placeholder and filled in, percent-encoded, only inside `tether-mcp` at request time. `update_mcp_server_async` (`tether-ffi/src/mcp_update.rs`) changes a saved server in place: it writes the new secrets first, swaps the rows in one transaction, then deletes the old secrets, so a failure keeps the saved config. An agent update is bound to the address on its approval card: if the saved server changed before the call ran, it fails and writes nothing. After an add, a failed test leaves the server saved and disabled. After an update the server keeps its state. A 401 or 403 gives the safe text "The server refused the credentials. Check the key." A saved key that is missing from the vault fails that server only. Settings can edit a saved server and import a pasted config (`preview_mcp_config`, `import_mcp_config`). The core parses the config on the device, and keys inside it go straight to the secret store without passing through the chat. A server that is skipped with a problem adds no variable to the form. A URL placeholder that Tether cannot use (for example `${API-KEY}`) is kept in the URL and blocks that server, so the endpoint is never changed silently. A key in an imported URL query (a parameter named like key, token, secret, password, or auth, read after percent-decoding the name) is moved into the secret store as a `${NAME}` placeholder, decoded once. If such a key cannot be stored (more than 8 keys, a decoded value over 4096 bytes, or a value that is not text), the server is skipped with a problem. A key in a path or a fragment is kept as it is. Every manager that opens the same database registers itself in `tether-ffi/src/mcp_live.rs` (the Settings manager and one per session, held as weak references). After a Settings add, edit, enable switch, tool setting, remove, or import, or an agent add or update, `sync_server` gives each other manager the new definition and refreshes its tools in a detached task, so an open session sees the change without a reopen and a busy session never blocks the save. The task waits for a busy session for up to 5 minutes, and each change has a sequence number per server, so an older change that is still waiting is skipped once a newer one exists. A per-server lock (`mcp_update_lock.rs`) makes two updates of one server run one after the other, so the second reads the secret references the first wrote. A change that only touches a tool's setting keeps the open session and its tool list; any other change closes the session and clears the list, and a failed close of the old connection (for example a revoked key) does not stop the new definition from being installed. A failed agent add disables the server in every open session, not only the one that added it. A call to an MCP tool carries a stamp of the connection its card showed (the URL, header names, and URL secret names for HTTP; the command, arguments, variable names, and working folder for stdio, never a value). `McpManager::call_checked` compares it under the server lock before it connects or starts a process, so an edit between the card and the approval makes the call fail with "The MCP server changed after you approved this call. Ask again."

### Android (`android/`)

| Module | Owns |
|---|---|
| `app` | Activity, navigation graph, dependency setup, flavors, and the placeholder screens in `shell/` until feature modules exist |
| `core-bridge` | Generated UniFFI Kotlin, the `CoreClient` wrapper that turns callbacks into `Flow`s, platform callback implementations |
| `designsystem` | Theme, tokens (generated from `tokens/tokens.json`), bundled fonts, shared components |
| `feature-onboarding` | First-run screens |
| `feature-projects` | Project list, create, clone, import, project home (P2-13 adds a detail screen over the current home sources; persisted project data remains) |
| `feature-session` | Transcript, composer, approvals, status line, pickers |
| `feature-diff` | Diff view, hunk actions, checkpoints list |
| `feature-files` | File tree, file viewer |
| `feature-runs` | Run console, Linux mode setup, CI runs list |
| `feature-settings` | All settings screens |
| `service` | `AgentService`, notification channels, notification actions |
| `platform` | Keystore wrapping, biometric prompt, speech input, file picker, share intents |

Feature modules depend on `core-bridge` and `designsystem`, never on each other. Shared navigation routes live in `app`.

Status: at P0 the app shell is an exception to the rule that composables never call the core and the core is never called on the main thread: `TetherApp` starts the core and the Projects screen reads the version and sends the test event directly. All three calls return at once. The first feature screens (P1-11) move core calls behind ViewModels and `Dispatchers.IO`. At P0 the Gradle build has three modules: `app`, `core-bridge`, and `designsystem`. The `feature-*`, `service`, and `platform` modules are added in the phase that first needs each one. Convention plugins live in `android/build-logic` as precompiled script plugins.

## 4. Internal communication

- **Kotlin to Rust:** UniFFI async functions on a `TetherCore` object. Kotlin calls them from coroutines; UniFFI bridges Rust futures to suspend functions.
- **Rust to Kotlin:** one `EventSink` callback interface. The core sends `CoreEvent` values; `CoreClient` forwards them into a `MutableSharedFlow` with a 256-event buffer and `DROP_OLDEST` only for `TextDelta` events (other events never drop). ViewModels filter by session ID.
- **Rust to platform services:** callback interfaces implemented in Kotlin: `SecretsPlatform` (wrap, unwrap with Keystore), `NotifyPlatform` (approval requests when backgrounded), `NetworkPlatform` (connectivity changes).
- **Streaming text:** the core batches text deltas every 32 ms or 64 characters, whichever comes first, so Compose recomposes at most about 30 times a second.
- **Inside the core:** tokio channels. Each session has one actor task that owns its state; commands arrive on an `mpsc` channel, which serializes all changes to a session.

### The agent's view of its environment

The system prompt is built again on every turn. Its environment block comes from an `EnvironmentReport` that the core reads fresh each turn through an `EnvironmentSource` (`tether-engine/src/environment.rs`, the live source is `tether-ffi/src/sessions/environment.rs`): the project and its working folder, the installed sandbox packs, whether Linux mode is ready, not set up, or needs repair, whether CI is configured (it is not yet), the project network switch, the git repository state and remote, the GitHub login, the saved identity, the permission mode, the skill count, and the project type and its build and test commands when they can be told from the manifests (only script names are used). When a state changes between two turns, the next request carries a short "Environment changed" note on the last user message; the note uses fixed wording and sanitized names, is never saved, and the first turn of an actor has none. The `environment` tool returns the same report and what is missing, and `/doctor` and Settings, Agent readiness show it to the person through `environment_report(project_id)`.

Run errors go through one hint table (`executors/hints.rs`) and end with a `Next:` line that names the next move. Linux mode readiness and the skill catalog are read when a tool runs, not when the session opens. The prompt snapshot (memory, vault slice, skills index) stays frozen on purpose.

Command line `git` in Linux mode gets the saved identity, `GIT_TERMINAL_PROMPT=0`, and `safe.directory` for `/workspace`, and no credentials. A single `git push`, `pull`, `fetch`, `clone`, or `ls-remote` can use the person's GitHub login when the run carries `git_auth: true` and the person approves that exact command (the effect always asks, in every mode, and is never remembered). Before it asks, the host also reads the repository's `.git/config` against an allow-list, checks that the network switch is still on, and pins git to the repository it checked; the approval shows the command, the working folder, and the remote. See `docs/specs/agent-environment-awareness.md` section 6.4 for the hardening and the residual risk.

`ask_user` takes up to four questions per call, each single or multiple choice with an Other answer, and the answers come back as a structured list (`answer_questions`).

## 5. Key flows

### 5.1 One turn

1. UI calls `send_message(session_id, text, attachments)`.
2. Session actor stores the message, builds the request: system prompt, instructions, tool schemas, context, message.
3. Provider adapter streams the response. Text deltas become `TextDelta` events.
4. For each tool call in the response: validate arguments against the schema; run the path guard; check permissions.
   - Allowed: run the tool, emit `ToolStarted` and `ToolFinished`.
   - Needs approval: emit `ApprovalRequired`; the actor waits for `approve` or `deny`.
   - Blocked: return an error result to the model explaining the mode.
5. If the tool calls included edits, close the edit batch: write the checkpoint, run the quality gate, emit `DiffReady` and `QualityReport`.
6. Send tool results back to the model; repeat from step 3 until the model ends the turn or the user interrupts.
7. Store usage; emit `UsageUpdated`, then `TurnFinished`.

A tool result longer than 16 KiB keeps its first 4 KiB and last 1 KiB in the transcript. The full text is saved as a blob (`tool_loop/offload.rs`, `offload_result`), and its hash becomes the `result_ref` of the tool result. `SessionRuntime.tool_result_full(session_id, blob_id)` (`toolResultFull` in Kotlin) returns up to 4 MiB of that text. It answers only for a blob that a tool result in the same session references (`tether-ffi/src/sessions/tool_results.rs`). The tool card shows the preview and a Load full output action.

### 5.2 Approval while backgrounded

1. Actor emits `ApprovalRequired`.
2. `CoreClient` sees no foreground activity; calls `NotifyPlatform.show_approval`.
3. Notification shows the action summary with Allow and Deny.
4. Tapping an action sends a `PendingIntent` to `ApprovalReceiver`, which calls `approve` or `deny` on the core.
5. Actor resumes the turn and updates the service notification.

### 5.3 Executor routing

1. `run` arrives with a command and optional executor.
2. If an executor is named and available, use it.
3. Else read `.tether/config.toml` `[exec]` rules: first matching pattern wins.
4. Else use built-in rules: sandbox for commands whose program is in an installed runtime pack; Linux mode for package managers and compilers if installed; CI otherwise.
5. If the chosen executor is unavailable (for example Linux mode not installed in the `play` flavor), fall to the next and include the reason in the tool result.

### 5.4 CI run

1. Ensure `.github/workflows/tether.yml` exists on the work branch; if not, propose adding it as an edit.
2. Commit pending changes to the work branch (with approval per mode) and push.
3. Dispatch the workflow with the command as input; read the run ID.
4. Poll every 10 s with backoff up to 60 s; emit `CiRunProgress` on each poll.
5. On completion, fetch logs, trim to the failing step, parse file and line references, return the result to the model.

Each poll sends one `CiRunProgress` event from `tether-ffi/src/ci_service.rs`, with the run ID, status, conclusion, elapsed time, attempt number, and the jobs of the latest poll. The poller in `tether-ci/src/poll.rs` builds the job list for each update. The event keeps at most 50 jobs, cuts each name to 200 characters, and reports a job status of `in_progress` as `running`. `ToolFinished` carries the process exit code and the duration in milliseconds for the `run` tool, and both are empty for other tools and for a run that timed out or was cut.

### 5.5 Rewind

1. User picks a checkpoint and a restore option.
2. Actor stops any running turn.
3. Files: write back each blob; delete files that did not exist at the checkpoint.
4. Conversation: mark later messages as rewound (kept in the database, hidden from context).
5. Emit `SessionRewound`; UI reloads the transcript.

P2-08 lists checkpoints newest first. The session actor cancels an active turn before it handles a rewind command and sets the session to Idle after a successful restore. File restore reads every checkpoint from the selected batch onward in reverse edit order, verifies all blobs and guarded paths before writing, restores prior bytes through temporary files, and removes files that did not exist before an edit. Conversation restore marks the checkpoint's assistant call and all later messages as rewound. New provider requests omit those messages. The UniFFI session runtime lists checkpoints, and its session runner accepts all three restore options. A conversation-only rewind works without a workspace runtime.

### 5.6 Linux mode setup

1. User enables Linux mode in Settings (`full` flavor only).
2. Core fetches the signed manifest, verifies the signature with the public key compiled into the app.
3. Downloads the Alpine mini root filesystem, checks its SHA-256 against the manifest, extracts it under `linux/rootfs/alpine/`.
4. Runs `apk add` for the base package list through PRoot, with network allowed for setup only.
5. Marks the environment ready and stores the Alpine version.

Executor configuration is refreshed at app start. When `proot_path` is supplied, the PRoot loader path is required and both paths must be absolute. The saved configuration is replaced on each call, and Linux readiness requires both files and a ready root filesystem.

Each project keeps one network choice in `project_network` (migration 0024, `tether-store/src/project_network.rs`): unset (ask), on, or off. A Linux run that needs the network reads the choice in `tool_loop/network.rs` (`network_access`). When the choice is unset, the run raises a `NetworkAccess` approval, which the user can allow once, allow always (saving on), or deny (saving off). An off project blocks the run with a hint to turn the network on in Settings, Executors. Bypass mode skips both the choice and the question.

### 5.7 Second-model review

`/review` (`CommandKind::Review`) sends the pending diff to a second model that the user picks with `set_review_model`. The choice is saved as `review_model` in `app_settings` (`tether-ffi/src/review.rs`, `ReviewRuntime`). `tether_engine::review::run_review` sends one prompt with no tools and a diff cut to 128 KiB (`tether-engine/src/review/mod.rs`), then parses the answer as review JSON. Each finding carries a file and a line, and the review is saved in the session as a system note. With no saved review model, the review uses the first other provider that has a key, together with a model from that provider's catalog. If no other provider qualifies, it uses the session's own provider and model.

## 6. State machines

### Session

```
Idle ──send──▶ Requesting ──first token──▶ Streaming
Streaming ──tool call──▶ CheckingTool
CheckingTool ──allowed──▶ RunningTool ──done──▶ Requesting
CheckingTool ──needs approval──▶ AwaitingApproval ──approve──▶ RunningTool
AwaitingApproval ──deny──▶ Requesting (with denial result)
Streaming ──end of turn──▶ Idle
any active state ──interrupt──▶ Idle (turn marked Interrupted)
any active state ──network lost──▶ Paused ──network back──▶ previous state
any active state ──process death──▶ (on relaunch) Interrupted ──resume──▶ Requesting
any active state ──fatal error──▶ Failed ──retry──▶ Requesting
```

### Tool call

`Proposed → (Allowed | AwaitingApproval) → (Running | Denied | Blocked) → (Succeeded | Failed | TimedOut | Cancelled)`

### CI run

`Preparing → Pushing → Dispatched → Queued → InProgress → (Succeeded | Failed | Cancelled | TimedOut)`

### Linux environment

`NotInstalled → Downloading → Verifying → Extracting → InstallingPackages → Ready`; any step can go to `Broken`, from which **Repair** restarts at `Downloading` and **Remove** returns to `NotInstalled`.

### Provider connection

`Unset → (Ok | BadKey | NetworkError | Blocked)`. `Testing` is a screen state only: it is never written to the database, so a test that dies with the app cannot leave a provider stuck on "testing" (a stored `testing` reads back as `Unset`). Saving a new key, or removing the key, returns the provider to `Unset`.

P1-10 tests a saved key with the provider's model-list request (`ModelCatalog::list_models`), which returns data without generating tokens. OpenRouter's model list is public and answers 200 for any key, so its test first calls `GET /key` (`ModelCatalog::verify_key`), which needs a valid key, and lists the models only when that succeeds; the screen shows both URLs. The check lives in `tether-engine` (`check_provider`) and runs for at most 20 seconds. A blank key is `BadKey` with no request. The result maps as follows:

| Result | Status |
|---|---|
| Model list returned | `Ok`, and the list is cached (24 hours, see the `models` table) |
| HTTP 401, or 403 | `BadKey` |
| OpenAI 403 with code `unsupported_country_region_territory` or a "country, region, or territory" message; Gemini 400 or 403 with a "location is not supported" message | `Blocked` |
| Network failure, timeout, server error, rate limit, bad response | `NetworkError` |

Only those two documented signals count as a region block, because for Anthropic, OpenRouter, DeepSeek, and Gemini a 403 means a permission or key problem. `ProviderSettings` (`tether-ffi`) reads the wrapped key through `SecretVault`, calls the engine, and saves the status, the test time, and the key reference in `provider_configs`; the key itself never leaves the core except through `reveal_key`, which Kotlin calls only after a biometric or screen lock check. `test_target` returns the exact URL of the request, so the screen can show it before the user taps Test connection. Removing a key also clears that provider's cached models.

### App update

`Idle → Checking → (UpToDate | Available) → Downloading → Ready → (NeedsPermission →) Installing → Installed`; any step can go to `Failed`, from which the screen offers the step that failed again. On the Play build `Available` ends at an "Open Google Play" button: that build never downloads or installs.

The check, download, and verification live in `tether-engine` (`updates`) and run for the Kotlin layer through the `Updater` object in `tether-ffi`:

- **Check.** `GET https://api.github.com/repos/khanblair/tether/releases/latest` with no credentials and no user data (the only identifying header is `User-Agent: tether-updater`). Drafts and pre-releases are ignored (releases are never pre-releases, D21). The tag must be `v` plus three numbers; versions compare as numbers, so `0.0.10` is newer than `0.0.9`. A newer release needs an asset named exactly `tether-full-v<version>.apk` and one named exactly `SHA256SUMS`. The check is limited to 20 seconds and the response to 1 MiB.
- **Download and verify.** The core fetches `SHA256SUMS` (up to 64 KiB) and takes the one line for the APK name, streams the APK into a `.part` file while hashing it, and keeps it only when the SHA-256 matches. Wrong digest, wrong size, a stream longer than the published size, a file over 256 MiB, or a cancel deletes the partial file. File names are built only from the strict `tether-full-v<digits>.<digits>.<digits>.apk` pattern. A file that was already downloaded and still matches is reused. Older downloads are removed.
- **Network rules.** HTTPS only. Redirects (GitHub serves the asset through a storage host) are followed at most 5 times and only to `github.com`, `api.github.com`, or a host ending in `.github.com` or `.githubusercontent.com`; no `Authorization` header is ever sent. The app never sends URLs back to the core: `download(version)` uses the release the last `check` found.
- **Install.** Kotlin hands the verified file to `PackageInstaller` (`full` build only, which declares `REQUEST_INSTALL_PACKAGES`; the Play build does not). Android shows its own confirmation and refuses an APK signed with a different key, so a swapped file cannot replace the app. The first install asks the user to allow installs from Tether in system settings.
- **When it runs.** `UpdatesController` checks in the background when the app starts and each time the app comes to the front, when a check is due: the last finished check is over 6 hours old, none ever finished, or an earlier launch found a newer version that the person has not closed and this launch holds no release yet. Failures stay silent and are not recorded as a check, so one failure (no network at launch) does not silence the next ones. It checks again whenever About opens. A newer version shows as a dot on the bell and an Updates item in Needs attention, and in Settings. It also opens the update sheet, a bottom sheet over any screen (never over the lock screen or the first-run flow). Update at the offer starts the download in the background and the sheet steps aside, so the person keeps using the app; the controller lives as long as the process, and a swipe, a tap outside, or Back during the download only hides the sheet (`promptHiddenPhase`, never saved) and never cancels it. When the download is verified the sheet opens again with Restart and Later. Restart hands the file to `PackageInstaller`; Android shows its own confirmation and closes Tether while it installs, so the person opens it again after. Later hides the sheet for now and saves nothing, so About and Needs attention still offer Install. Not now at the offer closes it for that version and the app remembers it (`promptDismissedVersion` in the `updates` preferences), so the next launch stays quiet until a newer release is out. A development build never checks, so About has a Preview the update prompt button there that shows the sheet with a sample release.

Each flavor has its own `UpdatePolicy` (`android/app/src/full` and `android/app/src/play`). The `full` policy checks in the background and when About opens, and it shows the banner. The `play` policy makes no automatic or manual check, so it sends no GitHub request and shows no banner. About says "Updates come from Google Play" and opens the Play listing instead.

## 7. Data model

SQLite database at `databases/tether.db` (Android's own database folder, next to `files/`, not inside it), WAL mode, foreign keys on. IDs are ULIDs stored as text. Times are Unix milliseconds. The core finds the app's files folder from the database path (`tether-ffi/src/app_paths.rs`): the `databases` folder maps to its sibling `files`, so the agent's memory, skills, attachments, and checkpoint blobs sit in the same folders the Memory, Skills, and Storage screens use. Data an older build wrote in the `databases` folder (attachments, blobs, memory, skills, executors, and instructions) moves to `files/` once per run, entry by entry: a name that already exists in `files/` is kept, and a symlink is never followed.

| Table | Columns | Notes |
|---|---|---|
| `projects` | id, name, path, root, remote_url, default_branch, default_provider, default_model_id, default_mode, created_at, opened_at, pinned | `path` is a safe name relative to the project's root: the private default unless the project has its own. The optional `root` is an absolute folder. The last 8 ULID characters make `path` unique across roots. A `CHECK` rejects empty, absolute, and `..` paths. Project lists count sessions and sort by newest session activity |
| `app_settings` | key, value | `new_project_root` is the saved root for projects created after the setting changes |
| `sessions` | id, project_id, title, provider, model_id, mode, status, created_at, updated_at, cost_micros, tokens_in, tokens_out, reasoning_effort, archived, pinned | `cost_micros` is USD × 1,000,000. `reasoning_effort` is `low`, `medium`, `high`, or NULL for the model default (migration 0014); the engine sends it only to a model whose catalog entry says it reasons. `archived` is 0 or 1 (migration 0015): archived sessions leave the project lists, the session search, and the transcript search, and stay loadable. `pinned` is 0 or 1 on `sessions` and on `projects` (migration 0025): a pin is not activity, so it never changes `updated_at` or `last_activity_at`, and it works while a turn runs |
| `messages` | id, session_id, role, seq, created_at, rewound | role: user, assistant, tool, system_note |
| `message_parts` | id, message_id, seq, kind, body_json | kind: text, image_ref, citations, tool_call, tool_result, thinking, compaction_summary |
| `tool_calls` | id, message_id, tool, args_json, status, executor, started_at, finished_at, result_ref | `result_ref` points to a blob for large results |
| `approvals` | id, tool_call_id, decision, reason, decided_at, via | via: app, notification |
| `permission_rules` | id, project_id, tool, pattern, executor, created_at | from "Always allow this" |
| `checkpoints` | id, session_id, message_id, created_at | one per edit batch |
| `checkpoint_files` | checkpoint_id, path, blob_hash, existed | `existed = 0` means the file was created in the batch |
| `quality_reports` | id, checkpoint_id, findings_json, blocking_count | |
| `runs` | id, tool_call_id, executor, command, exit_code, duration_ms, output_ref, ci_run_id | |
| `provider_configs` | provider, secret_ref, base_url, status, tested_at | no key material; `secret_ref` names the wrapped secret |
| `github_token_info` | kind, scopes_json, login, can_read_repos, checked_at | persisted GitHub token metadata; token material stays in the vault |
| `models` | provider, model_id, display_name, context_window, max_output_tokens, input_price_micros, output_price_micros, cache_read_price_micros, cache_write_price_micros, price_source, caps_json, position | catalog rows in provider order; prices are USD × 1,000,000 per million tokens, NULL when unknown |
| `models_fetch` | provider, fetched_at | last successful catalog fetch, including an empty list; Unix milliseconds |
| `mcp_servers` | id, name, url, transport, command, args_json, secret_ref, enabled | `transport` is `http` or `stdio` (migration 0023); `mcp_server_env` holds each environment name with a secret reference |
| `usage_daily` | day, provider, model_id, project_id, tokens_in, tokens_out, cost_micros | for charts and budgets; `day` is a UTC date, `YYYY-MM-DD`; no foreign key on `project_id`, so cost history outlives a deleted project |
| `message_fts` | FTS5 virtual table over text parts: part_id, session_id, message_id, body | migration 0002 backfills rows and triggers track edits and rewinds; bundled SQLite with FTS5 |
| `vault_notes`, `vault_links` | Schema 0020 | A rebuildable cache of the vault files, keyed by `vault_id` (no foreign key, so a vault can be indexed before it has a row). `vault_notes` holds path, title, frontmatter and headings as JSON, tags, mtime, size, content hash, and the index time. `vault_links` holds the source path, the raw target, the kind (`wikilink` or `embed`), the resolved path (null when the note does not exist yet), and the line. The folder stays the source of truth: the core can delete and rebuild both tables at any time |
| `skill_usage`, `skill_disabled`, `skill_settings`, `skill_changes` | Skill state kept in the database | The list of skills is read from the skill folders on every start. There is no `skill_index` table |

P2-07 stores edit snapshots as zstd-compressed files under a private blob folder, named by BLAKE3 hash. The engine captures prior bytes through `PathGuard` before approved tool edits; the store writes blobs and `checkpoints` and `checkpoint_files` rows, including paths that did not exist. Identical content has one file. Cleanup of unreferenced blobs and shared storage for large tool results and run output remain pending.

Migrations are numbered SQL files in `core/crates/tether-store/migrations/`. At core start each one newer than the database runs in its own transaction, and the version is kept in `PRAGMA user_version`, written in the same transaction, so a failed migration leaves the database at the version before it. Foreign keys are off while a migration runs, because rebuilding a parent table to change a `CHECK` list would otherwise delete its children, and `PRAGMA foreign_key_check` must pass before the migration commits. A second opener that waited for the write lock skips migrations already applied. A database newer than the app is refused. Tables use `STRICT`, and enum columns have `CHECK` lists that a store test keeps equal to the text forms in `tether-types`.

Status: schema 0001 (P1-02 and P1-09) creates `projects`, `sessions`, `messages`, `message_parts`, `provider_configs`, `models`, `models_fetch`, and `usage_daily`. The other tables arrive in numbered migrations with the task that first uses them. Until a release opens the database, 0001 may change; after that, only new migrations may. Migrations 0021 to 0024 add `sessions.web_search`, the `citations` part kind, the stdio MCP columns and `mcp_server_env`, and a nullable `project_network.allowed` (null means ask).

## 8. API

The core's API is the UniFFI surface. There are no HTTP routes.

The session tool registry includes these Git actions. `git_init` is available for every project workspace, including one with no `.git` directory or saved remote. `github_repo_create` saves the returned remote before later push and pull request calls.

| Tool | Effect | Approval |
|---|---|---|
| `git_init` | Initialize the local repository on the requested default branch | Workspace edit |
| `git_status` / `git_diff` / `git_log` | Read local repository state | None |
| `git_commit` / `git_branch` | Change local repository state | File edit rules |
| `github_repo_create` | Create a GitHub repository, add `origin`, and save the project remote | Push rules, always except Bypass |
| `github_api` | Call the GitHub REST API or GraphQL (`POST /graphql`) as the signed-in user, for anything the token allows. The host is always `api.github.com`; the token is added in the core and never shown to the model; paths are checked after percent-decoding; responses are redacted and capped at 48 KiB | GET and GraphQL queries: network rules (ask, except Bypass). POST, PUT, PATCH, GraphQL mutations: push rules. DELETE, sensitive paths (keys, emails, hooks, collaborators, members, secrets, transfer, installations), a ref update with `force: true`, and a GraphQL ref mutation: always ask, even in Bypass. The approval shows the method, the path, and a short summary of the body (a GraphQL query is collapsed to 160 characters; other bodies are compact JSON with secret-looking fields hidden, cut to 200 characters) |
| `git_push` / `pr_create` / `pr_status` | Push or use the saved remote repository | Existing remote-action rules |
| `run` with `background: true` | Start a Linux process that stays alive until it exits or is stopped; keeps a 256 KiB log ring and detects a local port | Linux run approval; the approval says it keeps running until stopped |
| `process_list` / `process_logs` | Read session-owned background process state and recent output | None |
| `process_stop` | Stop one session-owned process tree | Linux run approval |
| `preview` | Ask the app to open a guarded HTML file or an owned loopback server | None |
| `explore` | Run a read-only sub-agent on a task and return its short report. The nested loop sees only `read_file`, `list_dir`, `glob` and `grep`, runs in Plan mode with every approval denied, and keeps its messages in a scratch store that is deleted when the call ends. Limits: 8 exchanges, 40 tool calls, 120 seconds, a 6,000-character report. Its model usage is recorded on the parent session and checked against the parent budget. The parent sees the report fenced as data | None |
| `drive_list` / `drive_read` / `sheets_read` | Read files and Sheet ranges that Tether created in Google Drive. Present only when the build has a Google client and the person signed in; see `docs/specs/google-workspace.md` | Network read rules |
| `drive_create` / `drive_update` / `sheets_write` | Create or change a Google Drive file or a Sheet range. A write is refused when it holds a secret, and it waits for approval in Plan mode | Network write rules |

`pr_create` returns a text card. `create_pr` in `tether-engine/src/tool_loop/git_tools/remote.rs` calls `pr_card` (`remote_cards.rs`), which adds the check runs for the head commit and the pull request comments. Before the request goes to GitHub, `reject_pr_prose` runs `check_prose` from `tether-quality` on the title and body.

### Commands (Kotlin calls Rust)

| Function | Purpose |
|---|---|
| `init(config: CoreConfig, sink: EventSink, platform: PlatformCallbacks)` | Start the core |
| `ProjectRuntime.create_project(name)` / `list_projects()` / `load_project(id)` | Save a project and its workspace, then read project details; clone, import, and user deletion follow |
| `ProjectRuntime.workspace_location()` / `set_new_project_root(root)` | Read the private default, saved new-project root, and effective root; validate and save a root for new projects without moving existing projects |
| `SessionRuntime.list_sessions(project_id)` / `create_session(project_id, provider, model_id)` / `load_session(id)` / `default_model(provider)` | List or open sessions and read the first saved model id |
| `send_message(session_id, input: UserInput)` | Start a turn |
| `approve(tool_call_id, scope: ApprovalScope)` / `deny(tool_call_id, reason)` | Approvals |
| `interrupt(session_id)` / `resume(session_id)` | Turn control |
| `recover_interrupted_sessions(database_path) -> u32` | Mark turns left active by a dead process as `Interrupted`; call once at process start, before building any runtime, and get the count of changed sessions |
| `SessionRuntime.set_session_mode(session_id, mode)` / `set_session_model(session_id, provider, model_id)` / `set_session_reasoning(session_id, effort)` / `rename_session(session_id, title)` / `list_models(provider)` / `session_usage(session_id)` | Session settings and the model picker; model and mode changes are refused while a turn runs, and the app reopens its `SessionRunner` after one |
| `SessionRuntime.bypass_active(session_id)` | Reads from the shared mode lock; never waits for a running turn |
| `SessionRuntime.session_usage(session_id)` | Reads the context size from a lock the actor shares with `SessionHandle::context_usage`; never waits for a running turn. The app reloads its snapshot (transcript included) on every event, so any call in that path that waits on the actor holds the sent message back until the reply ends |
| `SessionRuntime.search_sessions(project_id, query)` / `search_transcripts(phrase, limit)` | Title and text search in one project, and full-text search of saved messages (limit 50) |
| `SessionRuntime.pin_session(session_id, pinned)` / `ProjectRuntime.pin_project(project_id, pinned)` | Pin or unpin a session or a project without changing its activity time. The session and project views carry `pinned` |
| `SessionRuntime.archive_session(session_id, archived)` / `list_archived_sessions(project_id)` / `delete_session(session_id)` | Archive or restore a session without changing its activity time, list a project's archived sessions, and delete a session with its messages, checkpoints, and todos; archive and delete are refused while a turn runs |
| `FilesRuntime.list_dir(project_id, dir, show_ignored)` / `read_file(project_id, path)` / `read_file_bytes(project_id, path, limit_bytes)` / `search_file_names(project_id, pattern, limit)` / `search_file_text(project_id, text, limit)` | Browse, preview (256 KiB, binary detection), and search a project's files, read only, through the path guard; `read_file_bytes` returns the bytes of one file for the Preview, up to 10 MiB, never under `.git`; `.git` and symlinks are never listed, ignored files are hidden unless asked |
| `ProjectRuntime.set_project_defaults(project_id, provider, model_id, mode)` | A project's default model pair and permission mode; the pair is set or cleared together |
| `MemoryRuntime` (`read`, `apply`, `frozen_block`), `SkillsRuntime` (`list`, `read`, install preview, approval, upkeep), `VaultRuntime` (`search`, `read`, `write`, `append`, `links`, `orphans`, `map`) | Capped memory files, skill folders, and the Markdown vault; each takes its directory and rejects escapes and symlinked files. Android exposes quarantine preview, approval, enable/disable, and prune-only upkeep; vault sync and import follow |
| `list_checkpoints(session_id)` / `rewind(checkpoint_id, what)` | Rewind |
| `SessionRunner.rewind_to_message(message_id)` | Stop a running turn and hide that message and every later one, for edit and regenerate; files are not restored, it works without a workspace runtime, and an unknown message id is an error that changes nothing |
| `get_diff(project_id, scope)` / `apply_hunk_action(...)` | Diff review |
| `run_command(project_id, cmd, executor)` | User-initiated run; the model-facing `run` tool also accepts `background: true` in Linux mode |
| `open_linux_shell(project_id, rows, cols, sink)` | Opens one interactive Alpine shell, optionally mounted on a project's `/workspace`, with its saved network policy |
| `LinuxShellSession.write(bytes)` / `.resize(rows, cols)` / `.terminate()` | Sends terminal input, changes the pty size, or kills the shell; one executor runtime allows one open shell |
| `LinuxShellSink.on_output(bytes)` / `.on_exit(code)` | Receives ordered terminal chunks of at most 8 KiB and one shell exit callback from a Rust reader thread |
| `SessionRunner.list_processes()` / `stop_process(process_id)` | Read or stop session-owned background processes directly from their shared table; these calls do not wait for a running turn, and stopping an unknown process returns `NotFound` |
| `process_list` / `process_logs(id, tail)` / `process_stop(id)` / `preview(path, url)` | Agent tools for process inspection, output, stopping, or a guarded Preview request; `preview` accepts exactly one target |
| `set_provider_key(provider, key)` / `test_provider(provider)` / `list_models(provider)` | Providers |
| `github_device_start()` / `github_device_poll(code)` / `github_set_token(token)` | GitHub auth; `github_status()` reports the persisted token kind (`CLASSIC` or `FINE_GRAINED`), scopes, login, and repository-read reach |
| `linux_install()` / `linux_repair()` / `linux_remove()` / `linux_status()` | Linux mode |
| `runtime_packs()` / `install_runtime_pack(id)` | Sandbox runtimes |
| `add_mcp_server(spec)` / `remove_mcp_server(id)` | MCP |
| `stage_mcp_env(tool_call_id, entries)` / `clear_mcp_env(tool_call_id)` | Keeps the secret values typed on the add-server approval card in memory for one call, or drops them |
| `usage(range, group_by)` | Cost data |
| `export_session(id)` | Markdown export |

`undo_hunk` (`tether-ffi/src/workspace_edit.rs`) reverts one diff hunk with `tether_workspace::revert_hunk`. It records a checkpoint before it edits, so the revert can be rewound. Undoing the hunk of a new file deletes the file only when its contents still equal the lines the hunk added. Otherwise it returns `HunkDoesNotMatch` and leaves the file alone. `highlight_text(path, text)` (`tether-ffi/src/highlight.rs`) returns the per-line spans that the file viewer draws, from `tether_quality::highlight`.

### Events (Rust calls Kotlin through `EventSink.on_event`)

Every event for one session carries its `session_id`, so ViewModels can filter on it. `SessionUpdated` is the source of truth for session state; the turn and network events add detail the state cannot hold, and the engine emits them from the same transition so they never disagree.

`SessionUpdated`, `TextDelta`, `ThinkingDelta`, `ToolProposed`, `ApprovalRequired`, `ToolStarted`, `ToolOutput` (streaming run output), `ToolFinished`, `DiffReady`, `QualityReport`, `PlanReady`, `TodoUpdated`, `AskUser`, `CiRunProgress`, `CompactionDone`, `UsageUpdated`, `TurnFinished`, `TurnInterrupted`, `TurnFailed`, `SessionRewound`, `LinuxStatus`, `RuntimeStatus`, `ProviderStatus`, `NetworkPaused`, `NetworkResumed`, `ProcessChanged`, `PreviewRequested`, `BudgetPriceUnknown`.

Status: P1-01 defines `Ready` and `Test` (from P0), `SessionUpdated`, `TextDelta`, `ThinkingDelta`, `ToolProposed`, `ApprovalRequired`, `ToolStarted`, `ToolOutput`, `ToolFinished`, `UsageUpdated`, `TurnFinished`, `TurnInterrupted`, `TurnFailed`, `NetworkPaused`, `NetworkResumed`, and `ProviderStatus`. `ProcessChanged` and `PreviewRequested` are now defined for the core Preview flow. `DiffReady`, `QualityReport`, `PlanReady`, `TodoUpdated`, `AskUser`, `CiRunProgress`, `CompactionDone`, `SessionRewound`, `LinuxStatus`, and `RuntimeStatus` arrive with the task that first emits them.

### Shared types

Defined in `tether-types` as plain Rust with no UniFFI code. `tether-ffi` converts the types the UI sees into UniFFI view types with a `View` suffix (`CoreEventView`, `MessageView`, `ModelRefView`, and so on). Ids cross the boundary as plain strings, and the Kotlin layer wraps them in value classes where it keeps them.

Present now: `ProjectId`, `SessionId`, `MessageId`, `ToolCallId` (newtypes over strings), `Role`, `MessagePart`, `Message`, `PermissionMode`, `Executor`, `Provider`, `ModelRef`, `SessionStatus`, `ToolCallStatus`, `ConnectionStatus`, `UsageSnapshot`, and `CoreError`. Later tasks add `UserInput`, `Attachment`, `ToolCallView`, `DiffSummary`, `Hunk`, `Finding`, and `Severity`.

`CoreError` is an enum with one variant per kind: `Internal`, `Network`, `Auth`, `RateLimited`, `InvalidInput`, `NotFound`, and `Cancelled`. Each variant carries a `message`. `retryable()` is true for `Network` and `RateLimited`. Over the FFI it is `CoreErrorView`, a record with `kind`, `message`, and `retryable`. Events such as `TurnFailed` carry it. It is a record and not a Kotlin exception, so events compare by value. The error type that commands return arrives with the first command that fails.

Rule: every type the UI sees is a view type built for display. Internal engine types do not cross the FFI boundary.

## 9. Files on disk

All under the app's private `files/` directory unless noted.

| Path | Contents |
|---|---|
| `workspaces/<project-path>/` or `<project-root>/<project-path>/` | Project files and `.git`; the path uses a name slug and a ULID suffix. Existing projects use the root saved on their row, while NULL uses the private default |
| `../databases/tether.db` (outside `files/`) | SQLite database with its `-wal` and `-shm` files |
| `blobs/<aa>/<hash>` | Content-addressed checkpoint snapshots (the data behind Rewind), zstd, deduplicated. Unreferenced blobs are removed by the cleanup in `Storage` (P12-10); a snapshot can also be pruned by retention while its row stays |
| `secrets/<ref>.bin` | The bytes `SecretsPlatform.wrap` returned (AES-GCM with a Keystore key: 12-byte IV, ciphertext, tag), after a 5-byte header (`TSEC` and a format version). `<ref>` allows only `a-z`, `0-9`, `-`, and `_`, up to 64 characters |
| `memory/MEMORY.md`, `memory/USER.md` | Agent notes and user profile, capped in size (F22) |
| `memory/vault/` | The Obsidian-compatible vault: plain Markdown notes, `index.md`, `log.md` (F23) |
| `skills/<category>/<name>/SKILL.md` | User skills, with optional `references/`, `templates/`, `scripts/`, `assets/` (F21) |
| `skills/.quarantine/`, `skills/.archive/` | Skills awaiting approval; skills archived by the upkeep job |
| `runtimes/<pack>/<version>/` | Runtime pack `.wasm` files and the precompiled `.cwasm` for this device |
| `linux/rootfs/alpine/` | Alpine root filesystem (`full` flavor). `alpine.previous/` and `alpine.partial/` sit next to it while a replace is in progress or after one |
| `linux/cache/` | The downloaded root filesystem image and its `.part` files |
| `linux/tmp/`, `linux/etc/`, `linux/git-baseline.json` | PRoot temp directory, generated network and askpass files, and the Git baseline |
| `executors/paths.conf` | Executor paths and the public keys that verify packs and the root filesystem; rewritten at app start |
| `crash/last.txt` | The last crash report (one file, overwritten). Secrets in the text are masked before it is saved (`CrashRedaction.kt`: header values, key shapes, URL credentials); this is best effort |
| `workspaces/.trash/` | A private project folder waiting to be deleted; finished at the next app start |
| `logs/tether.log` | Redacted core log, written through `LogGuard::write_line` (`tether-ffi/src/logging.rs`). The file rotates at 1 MiB and keeps three old copies |
| `cache/updates/`, `cache/exports/`, `cache/imports/`, `cache/vault-export/`, `cache/vault-import/`, `cache/camera/` (Android cache dir) | The downloaded update APK (256 MiB cap, older ones removed), zip staging, and camera photos waiting to attach. Android may clear them. The model catalog is in the database, not in a cache file |

Backups: Android cloud backup and phone-to-phone transfer are off (`allowBackup="false"`, D52), because a cloud restore returned chat history without its projects, checkpoint blobs, or keys, and Android caps cloud backup at 25 MB. The in-app backup is manual and local. Keys never go into it: they are wrapped by this phone's Keystore and cannot move to another phone. The backup is a zip with a manifest. `tether-backup` reads and writes it, and `BackupRuntime` (`tether-ffi/src/backup.rs`) creates it. It holds the database, the memory, skills, and artifacts folders, checkpoint blobs, and project archives. An optional passphrase encrypts the file. When `include_history` is off, the copied database drops chat history and keeps the projects. A restore is staged first and applied by `apply_pending_restore` before the app opens its database, and the outcome shows as a banner on Home. Staging rejects a backup whose database holds a project path that is absolute, empty, or has a `..` segment, as a corrupt backup, before it creates any folder. The data the restore replaces is kept as one recovery copy, `restore-previous`. The next applied restore replaces that copy, and a staged restore, not a leftover copy, blocks a new one.

## 10. Security model

**Assets:** API keys and GitHub token; the user's code; the user's money (provider usage, Actions minutes); remote repos.

**Threats and controls:**

| Threat | Control |
|---|---|
| Key theft from storage | Keys encrypted with an AES-GCM key held in Android Keystore (StrongBox when available); never written in plaintext; excluded from backup |
| A wrapped secret file copied over another reference (for example the GitHub token over a provider key, to send it to a third party) | The reference is passed to the platform as authenticated data when wrapping and unwrapping, so a file moved to another reference fails to unwrap |
| Keys leaking into logs, transcripts, exports | `tether-secrets::Redactor` masks known key formats and registered values. Core log lines and log exports use the same redactor (see the logs row below) |
| Agent-run code reading keys | Provider keys never enter executor environments. A git-auth run gets the GitHub token as a 0600 file in a per-run 0700 folder in app-private storage, bound to `/run/tether-auth` and deleted when the run ends (stale folders are swept at start); the environment holds only the path. The WASI sandbox sees only `/workspace` and `/tmp`. Linux mode binds the project folder, a temp folder, `/dev`, `/proc`, `resolv.conf`, `/etc/hosts`, and for git-auth runs the askpass file and the token folder. Any process of a git-auth run can read the token file while it runs. For that reason a git-auth run is refused while a background process runs, the run pins `GIT_COMMON_DIR` as well as `GIT_DIR` and refuses a repository that has a `commondir` file, and the askpass script answers only a prompt that names the host `github.com` (with or without a user name) over `https` |
| Path escape | Path guard canonicalizes every path, rejects `..` outside the root, rejects symlinks pointing outside, rejects writes inside `.git/` |
| Prompt injection via repo files or web content | Network tools, pushes, and non-sandbox runs need approval below Bypass; tool results are marked as data in the prompt; no tool can change permission settings |
| Destructive remote actions | Force push and remote branch delete ask in every mode except Plan, which blocks them, and they ask even in Bypass. A push to the default branch asks in Ask, AcceptEdits, and Auto, Plan blocks it, and Bypass allows it. Bypass is total by decision: it skips every other prompt |
| Tampered runtime packs or root filesystem | Signed manifest (Ed25519, key in the app) lists SHA-256 for every download; mismatch aborts |
| Tampered update APK | The Rust core downloads the APK and checks its SHA-256 against the release `SHA256SUMS`; the Kotlin layer then hands it to `PackageInstaller`, and Android rejects an APK signed with a different key. `SHA256SUMS` is not signed: the release workflow fails unless the APK carries the key pinned in `TETHER_CERT_SHA256`, so authenticity rests on that key |
| Runaway cost | Budgets with pause; cost visible at all times |
| Shoulder surfing and screenshots | Optional `FLAG_SECURE` (off by default); key reveal needs a biometric or the device PIN |
| Malicious MCP server | A server is added by the user in Settings, or by the agent only after the person approves a card that shows the exact URL or command, in every mode including Bypass (decisions D97 and D99). Each tool is approval-gated by default, except in Bypass, which runs the tools of a server the person added with no prompt. Server output is treated as data |
| An injected instruction that adds a server or steals a secret | `mcp_add_server` and `mcp_update_server` have the `McpAdd` effect, which asks in every mode except Plan (blocked) and cannot be allowed by a rule (`permissions/mod.rs`). The tools refuse any key value in an argument, a header name from a short deny list (Host, Content-Length, Accept, and similar), non-ASCII URLs, and invisible or direction-changing characters, so the card cannot show text that differs from what runs. Keys are typed on the card, never in chat or tool arguments. The card names the host that receives the keys, because an injected agent could point a real key at its own server. A stdio server runs only inside Linux mode |
| Tool output carrying instructions | `tool_loop/registry/fence.rs` wraps file, run, Git, GitHub, and PR results in `<tool_result>` tags marked as data, and escapes tag text inside the result. The fence goes only on the copy sent to the provider; the stored result and the app show the original text |
| Untrusted vault and skill text | `redact_untrusted` in `tether-memory` (vault prompt) and `tether-skills` (skill prompt block) masks known key prefixes such as `sk-`, `AIza`, and `ghp_` before the text enters the prompt. Skill bodies also sit in `<skill>` tags |
| Agent edits to its own instructions and config | File edits to `.tether/config.toml`, `tether.md`, `AGENTS.md`, `CLAUDE.md`, `.tether/skills/`, and `.agents/skills/` use the `ProtectedEdit` effect (`tool_loop/registry.rs`; names match without case). They ask in every mode except Bypass, and Plan blocks them. A sandbox or Linux run in Auto mode could change these files without asking, so `executors/run/protected_guard.rs` takes a snapshot of them before such a run and restores them after it, and the tool result says which file was restored. A parent folder that a run swapped for a symlink is replaced by a real folder, so a restore never writes through a link out of the workspace. Bypass and the modes that already ask for the run are not guarded |
| Saved writes by the agent | Memory, vault, and skill writes use the `StateWrite` effect, or `StateWriteGated` when the "ask before the agent changes" switch for that kind is on (`permissions/mod.rs`, `persistence_decision`; `tool_loop/knowledge_tools/mod.rs`). `StateWrite`: Plan blocks, Ask and AcceptEdits ask, Auto and Bypass allow. `StateWriteGated`: Plan blocks, Ask, AcceptEdits, and Auto ask, Bypass allows. An Always answer never relaxes either. The approval card shows the target path and a short preview |
| Stdio MCP server run without consent | `confirm_stdio_command` (`tether-ffi/src/mcp_support.rs`) returns `ConfirmationRequired` with the exact command line until the user confirms that same text. The check runs before any test or tool refresh starts the process, which then runs through the PRoot launcher. Environment values are stored as secret references, and only their names are listed |
| Spending at an unknown model price | The engine emits `BudgetPriceUnknown` and pauses the turn before the request when the model has no known price (`tether-engine/src/budget.rs`). The turn goes on only when the user continues, and it stops when the user cancels |
| Secrets or file text in logs and exports | `init_logging` (`tether-ffi/src/logging.rs`) writes `tether.log` through a `RedactingWriter` from `tether-secrets`. Settings, Storage, Export logs writes a redacted copy of the current and rotated logs through `redact_text_for_export`. Each log file is capped at 1 MiB, with three rotated copies |
| Screen capture of the app | Settings, Privacy has the switch "Hide Tether in screenshots and recent apps". It is off by default, and when on it sets `FLAG_SECURE` on the window at once (`MainActivity.kt`) |
| Network use without consent | A project's network choice is ask, on, or off (`project_network`, migration 0024). A Linux run that needs the network asks first unless the project is on or the mode is Bypass; Deny turns the project off. Section 5.6 has the details |

Network: provider, GitHub API, and `web_fetch` calls go through reqwest 0.12 with rustls and the bundled Mozilla root certificates (webpki roots, not the Android trust store), so a certificate authority the user installed on the phone is not trusted for them. Git over HTTPS (clone, fetch, push) goes through `gix`, which pulls reqwest 0.13 with `rustls-platform-verifier`. That verifier reads the Android trust store, so a certificate authority the user installed on the phone is trusted for git. `TetherApp` initializes it at start through `TlsInit` and the `org.rustls:rustls-platform-verifier` Android component; a public repository cloned over it on the Android 16 emulator on 2026-12-17. A clone gives `gix` the saved GitHub token only when `gix` asks for credentials, and only for `github.com`. `gix` asks with the repository URL alone (its host and protocol fields are empty), so the callback reads the host from that URL. A failed clone is sorted into access refused, repository not found, no connection, or another cause, and the app shows a message for each. The pre-clone repository check maps GitHub's errors the same way. The Android network security config allows no cleartext traffic except `127.0.0.1` for the local preview. `web_fetch` refuses `http://` URLs and loopback hosts, and the HTTP client is built with `https_only`.

## 11. Performance budgets

| Area | Budget |
|---|---|
| Cold start to first frame | Under 800 ms on the reference device; core init is lazy and off the main thread |
| Main thread | No FFI call on the main thread; all core calls from `Dispatchers.IO` or a dedicated dispatcher |
| Event delivery | Core to UI under 16 ms at p95 |
| Text streaming | Max 30 UI updates per second per session |
| Transcript | `LazyColumn` with stable keys; message models immutable; code blocks highlighted once in the core and cached |
| Sandbox | Engine and precompiled modules cached; instance creation under 100 ms p95 |
| Search | Index in memory per open project; grep runs on the blocking pool with a 2 s cap and partial results |
| Memory | Under 300 MB app total excluding Linux mode; tool results over 256 KB stored as blobs, not held in memory |
| Database | Writes batched per event; no query over 20 ms on the main session paths |
| APK size | Base APK under 35 MB per ABI; runtime packs downloaded on demand |

## 12. Key decisions and trade-offs

| Decision | Chosen | Alternatives | Trade-off accepted |
|---|---|---|---|
| Core language | Rust | Kotlin only; Go | More build complexity for a core that ports to iOS unchanged and runs Wasmtime and gitoxide natively |
| UI | Native Compose, later SwiftUI | Compose Multiplatform; Flutter; React Native | Two UI codebases later, for the best platform behavior (services, notifications, text input) |
| Bindings | UniFFI | Hand-written JNI | Some type-shape limits, for generated Kotlin and Swift from one definition |
| Default executor | WASM sandbox | Linux mode by default | Narrower runtime support, for speed, isolation, and iOS portability |
| Linux mode | PRoot + Alpine, opt-in, `full` flavor | No Linux mode; full VM | Platform and policy risk, for real tooling without a PC |
| Who adds an MCP server | The person in Settings (add, edit, import), or the agent through `mcp_add_server` and `mcp_update_server` after an approval card, in every mode (D97, D99) | Settings only; the agent adds with no card in Bypass | A prompt-injected agent can ask for a server, so the card shows the exact target, secrets never pass through the agent, and a stdio server runs only in Linux mode
| Heavy builds | GitHub Actions | Own cloud runners | Needs a GitHub repo and minutes, for zero infrastructure |
| Git | gitoxide | libgit2 via `git2` | Some features still maturing in gitoxide, for a pure Rust build with no C dependency |
| Storage | SQLite + blob files | An object database; flat JSON | Schema migrations to maintain, for queries and reliability |
| Server | None | Relay server for chat connectors and sync | Chat connectors only work while the phone runs, for no hosting cost and no data custody |
| Provider calls | From Rust | From Kotlin with OkHttp | Streaming code lives in Rust, so iOS reuses it |

## 13. Automated quality checks

Two separate systems: the in-app quality gate that checks the user's code, and the CI checks on Tether's own repo.

### In-app quality gate (product feature F12)

- Runs in `tether-quality` after each edit batch, on changed line ranges plus enclosing functions.
- Tree-sitter grammars bundled for: Python, JavaScript, TypeScript, TSX, Rust, Go, Kotlin, Java, Swift, C, C++, Ruby, PHP, HTML, CSS, JSON, YAML, TOML, Markdown, Bash.
- Rules are Rust structs implementing a `Rule` trait: `id`, `languages`, `default_severity`, `check(tree, source, changed_ranges) -> Vec<Finding>`.
- Slop word lists are data files (`core/crates/tether-quality/data/slop_words.txt`, `slop_patterns.toml`) so they can update without code changes.
- Budget: under 300 ms for a 20-file batch on the reference device; rules that exceed 50 ms on a file are skipped for that file and noted in the report.
- Thresholds and severities are overridable in `.tether/config.toml` under `[quality]`.
- Commit gate (P8-07): the staged changes are checked before a commit is written. `QualityCommitGate` (`tether-engine/src/quality/commit_gate.rs`) runs the rule registry and any configured linters. In Auto mode a blocking finding stops the commit. In other modes the commit goes ahead, and the findings are listed with the result (`tool_loop/git_tools/local.rs`). The gate reads the staged contents from the index and `HEAD`, not the working tree, so a fix made only in the working copy does not hide a staged finding. External linters read the working tree, so they run only for files whose working copy equals the staged copy. For any other file the gate adds an Info finding, `lint.skipped`: "linters skipped: the working copy differs from the staged copy". Linter availability is a lookup on `PATH` in `LinterSuite`, not a spawned probe.

### Tether repo CI (`.github/workflows/ci.yml`)

| Job | Runs |
|---|---|
| `rust` | `cargo fmt --check`, `cargo clippy -D warnings` (which carries the smell thresholds, proven by a fixture crate that must fail it), `cargo test`, `cargo ndk check` for both Android ABIs (bundled SQLite compiles C code), `cargo deny check` |
| `tooling` | Token generation is current and every contrast pair passes; `tools/slop-lint` tests, then slop-lint over `docs/`, `README.md`, and `strings.xml`; the file length check and its self test; the commit size check self test, and on pull requests no commit touching more than 15 files; the docs site builds and every link between its pages resolves |
| `bindings` | Regenerate UniFFI bindings and fail if they differ from committed output |
| `android` | `ktlint` and `detekt` (through `qualityCheck`; a fixture module must fail detekt), Android lint with warnings as errors, unit tests, `assemble` both flavors; uploads the debug APKs |

Not in CI yet: instrumented and Compose UI tests on an emulator (run locally with `just test-device`), the `bench` job, and the nightly live provider smoke tests. Slop-lint does not yet check code comments or commit messages.

Other workflows: `pr.yml` runs the `issue-link` check on every pull request and on every edit of its description. `pages.yml` builds and deploys the docs site on changes to docs, images, tokens, or the site tools, and after each successful `release.yml` run, so the download page links to the newest APK. `release.yml` runs on every push to `main` that changes more than docs. It picks the next version with `tools/release-version.sh` and publishes a signed GitHub Release (see development.md section 13).

`tools/slop-lint` reuses the same rule data as the in-app gate, so the product and the repo follow one definition of AI slop.

## 14. Skills, memory, and the vault


Three features that let the agent keep what it learns. They borrow designs from Hermes Agent (MIT) and from the Obsidian vault format, and they stay inside the phone-only rule: all of it is plain files plus SQLite on the device.

### Skills (F21, `tether-skills`)

A skill is a folder with a `SKILL.md`: YAML frontmatter, then Markdown instructions. The frontmatter parser reads one-line scalars, single and double quoted scalars, YAML block scalars (`>`, `>-`, `|`, `|-`), multi line plain scalars, and a one level `metadata:` map, and skips nested blocks it does not use (a `hooks:` map, a list), so skills written for Claude Code and Codex load unchanged. The format follows the open Agent Skills standard (agentskills.io), so skills written for other agents load unchanged.

| Frontmatter field | Rule |
|---|---|
| `name` | Required. Up to 64 characters, lowercase letters, digits, and hyphens. Must equal the folder name |
| `description` | Required. Up to 1,024 characters. Says what the skill does and when to use it |
| `license`, `compatibility`, `allowed-tools` | Read and shown; not enforced |
| `metadata` | String keys to string values. Tether-only settings use a `tether-` key prefix, so a skill stays valid elsewhere |

Locations, in order of precedence: project skills in `<workspace>/.tether/skills/` and `<workspace>/.agents/skills/` (a project skill needs the user's trust approval before it loads), then user skills in `files/skills/`, then bundled skills. Five skills ship in the app (`tether-skills/bundled/`: code-review, commit-message, debug-failing-test, git-workflow, and write-tests). They are embedded in the core and written to `files/skills-bundled/` each time a catalog is built (`tether_skills::bundled::materialize`, which rewrites a file only when it differs and refuses symlinks), because a source path baked in at compile time does not exist on a phone. `SkillDocument::prompt_block` applies `redact_untrusted` to a skill body and wraps it in `<skill>` tags before it enters the prompt.

**Progressive disclosure keeps the prompt small.**
1. The system prompt carries only an index: name, description, and category per skill, under a fixed token budget.
2. `skill_view(name)` loads the full `SKILL.md`.
3. `skill_view(name, path)` loads one reference file.

A skill added mid-session is announced in the next user message instead of rewriting the system prompt, so the prompt cache stays valid.

**The agent writes skills.** `skill_manage` supports `create` (with `file` it adds a reference file or script), `patch` (targeted find and replace, preferred), and `delete`. An optional `scope` is `user` (the default, `files/skills/`) or `project` (project sessions only; it writes `<workspace>/.tether/skills/`, refuses symlinks along the path, and says so when the project is not trusted yet, because a project skill loads only after the trust approval). A project write is a protected edit, like a file edit under `.tether/skills/`: it asks in Ask, AcceptEdits, and Auto, and Plan blocks it. The system prompt tells the agent to choose the scope and when to use the skill tools; a nudge after a multi-step workflow worth repeating, after an error it had to work around, and after the user corrects it is planned. Rule for content: lessons, not logs. An advisory check warns when a skill body passes 24,000 characters or it has more than 60 reference files.

**The agent installs skills.** `skill_install(url, scope)` takes a GitHub repository or folder URL, or an https link to a `.zip`, and runs the same pipeline as the Install sheet: download with a 5 MB cap, quarantine, static scan, then install unchanged. It installs only a clean scan; a blocked scan or one with warnings installs nothing and leaves the choice to the person in Skills, Install. It asks before it acts (a state write that asks in Ask, AcceptEdits, and Auto, and is blocked in Plan) and, when the project's network setting is off, asks for network access first. The skill is usable at once because the catalog is read again on every `skills_list` and `skill_view` call. For any other source the agent reads the page with `web_fetch` and writes a clean `SKILL.md` with `skill_manage`.

**Install sources.** The Install sheet and `skill_install` take a GitHub URL (a `/tree/<ref>/<folder>` URL picks one skill from a repository with several), a direct https link to a `.zip`, a picked ZIP file, or (sheet only) pasted `SKILL.md` text. A direct link must be https on a DNS name, never an IP address, `localhost`, or a `.local`, `.internal`, `.lan`, or `.home.arpa` name; redirects stay on https and such hosts; a custom DNS resolver drops loopback, private, link-local, carrier-grade NAT, multicast, and unique-local addresses, so a public name cannot point the download at the phone's network.

**Writes need approval by default.** Unlike Hermes, Tether stages agent-authored skill writes and shows them as a diff in the approval flow (principle: show before doing). A setting turns this off.

**Install.** A skill can be installed from a GitHub URL or a zip into `skills/.quarantine/`. Tether shows its files, runs a static scan (instructions to read secrets or send data elsewhere, shell downloads, hidden Unicode), and installs only on approval. Skill scripts never run outside the executors, and the router and permission modes apply to them like any command.

**Upkeep.** A prune-only job marks a skill stale after 14 days unused and moves it to `skills/.archive/` after 30. It never deletes, never touches pinned or hand-written skills, and makes no model calls.

### Memory (F22, `tether-memory`, `tether-store`)

Two small files plus search.

- **`MEMORY.md`** holds the agent's notes: environment facts, conventions, lessons. Capped at 2,200 characters. **`USER.md`** holds the user profile and preferences. Capped at 1,375 characters. Entries are separated by a section sign.
- **The `memory` tool** has `add`, `patch`, and `remove`, each with a target of `memory` or `user`. P11-08 adds the file store and validation; engine tool dispatch remains to be wired. There is no read action, because the content is already in the prompt. A write over the cap returns an error, and the agent must trim entries in the same turn. Exact duplicates are skipped. Every write is scanned for prompt-injection phrases, credential patterns, and invisible Unicode, and rejected on a hit.
- **Frozen snapshot.** The session actor loads an immutable snapshot of memory, the vault slice, and the skills index when it opens (`session_prompt_snapshot`, written once and reused for the life of the session). The target flow reads files once at session start and places them in the system prompt. Writes reach disk at once but enter the prompt only at the next session. This keeps the cached prompt prefix stable, which lowers cost on every provider that caches.
- **Session search.** Every message is indexed in SQLite FTS5 (`message_fts`). `session_search` returns the matching messages, not model summaries, and the agent can read around a hit. No model call is involved.

There is no external user-modeling service. Tether keeps no server, and extra model passes would cost the user tokens.

### Vault (F23, `tether-memory/vault`)

Long-term notes that outgrow two capped files go into a vault: a folder of plain Markdown that follows Obsidian's format, so it opens in Obsidian or any editor.

| Part | Rule |
|---|---|
| Notes | Markdown with YAML frontmatter. `description` is required. `type`, `tags`, `aliases`, `created`, and `updated` are used when present |
| Links | `[[Note]]`, `[[Note#Heading]]`, and `[[Note|alias]]`. Backlinks are computed |
| `index.md` | A catalog of notes by category, one line each. The agent reads it first |
| `log.md` | Append-only, dated entries. A correction is a new entry, never an edit |
| Map notes | A note with `type: moc` that only groups links for one area, such as a project. It gives the agent a bounded entry point instead of a vault-wide scan |
| `.obsidian/` | Never written by Tether |

**The map.** The core builds the view of notes and links from the folder, and caches it in the `vault_notes` and `vault_links` tables (schema 0020). The `vault_write`, `vault_append`, and sync paths update the rows for the notes they change, and a rebuild from the folder repairs the cache at any time, so the folder is the source of truth. A note that cannot be read or has no valid frontmatter is skipped and listed in `invalid` (the lint report shows it) instead of failing the whole view. The vault tools are `vault_search` (full text, tags, and links), `vault_read`, `vault_write` and `vault_append`, `vault_links` (outlinks and backlinks of a note), `vault_orphans`, and `vault_map`, which returns the neighborhood of a note out to a given depth within a token budget. The app shows the same data as a list view of map notes and neighbors. A force-directed graph view is not planned.

**Start of session.** A small injector adds a slice to the prompt: the head of `index.md`, the map note of the active project, and the last entries of `log.md`, within a fixed budget. The agent fetches full notes on demand.

**Checks on every write.** The note must have a `description`. Links that point nowhere are recorded as unresolved, not rejected. Size is capped. The text goes through the same scan as memory (prompt injection phrases, credential shapes, invisible characters). `log.md` rejects a replace, so it only grows. `/vault lint` reports notes that nothing links to, unresolved links, and notes that do not parse. Opening the vault creates `index.md` and `log.md` when they are missing, and a new note adds one line to each.

**Where the vault lives.** P11-15 adds a copy-based sync contract and fake-folder tests. The core has zip export and import and a sync that talks to a platform folder interface; the app implements that interface over the Storage Access Framework (Vault, Export and sync), and imports and sync skip a note that fails the write scan. A zip import adds the files in a fixed order, notes first and `index.md` and `log.md` last, so the report does not depend on how the file system lists a folder. The vault is in app-private storage (`files/memory/vault/`), because the Rust core cannot open Android content URIs and so cannot read a shared folder directly. Two ways in and out:
1. Export and import as a zip through the system file picker.
2. Folder sync: the user picks a shared folder (Storage Access Framework). The Kotlin platform layer copies changed files both ways, comparing hashes and modification times, when the user asks and after each turn that wrote to the vault. This lets Obsidian for Android open the same notes. The vault tools only ever see the private copy.

**Trust.** Vault and memory text is data, not instructions. It enters the prompt inside labeled blocks, and the system prompt says to treat it as untrusted. Writes are scanned like memory writes. Secrets never go in: the redaction layer from the S7 test covers memory and vault files.

### Phones are not desktops

Not copied from the sources: Honcho-style user modeling, LLM consolidation passes, a skills hub with remote browsing, the Obsidian graph view, Dataview, the Local REST API plugin, and desktop hooks.

## 15. Local artifacts and scheduled tasks

`tether-artifacts` owns typed Docs, Slides, Sheets, Design, and Data payloads, bounded revision snapshots, private storage, validation, versioned templates, formulas, filters, and portable export bytes. `ArtifactRuntime` exposes the contract through UniFFI. The Android library and editors own rendering and file pickers; the Android drawing stack renders image-aware PNG and slide PDF exports from the saved payload. A session reply reaches a review sheet first; creating the linked artifact is a separate, confirmed action.

`tether-schedules` owns task definitions, IANA time-zone recurrence, enabled state, due claims, and persisted run history. `ScheduleRuntime` exposes it through UniFFI. Android schedules alarms, restores them after reboot or time-zone change, starts a foreground session run, and posts the result or approval notice. The task runs on the phone and does not require charging. A disabled task cannot claim a new run; stopping an active run is a separate action. The persisted record distinguishes delayed, missed, blocked, failed, and completed runs. A task saves one of four permission modes: Bypass, Ask, Accept edits, or Plan. A new task starts in Bypass, and `schedules.json` carries a `version` so the one-time move of saved Ask tasks to Bypass runs once. Bypass is never saved on a session: the run starts its session in Ask and switches Bypass on in the open session, like the mode sheet does, and the service refuses any approval a Bypass run still raises (force pushes and logins) so the run never waits. A run creates its session with `create_scheduled_session`, which sets `sessions.origin = 'schedule'` (schema 28). The session lists, the project session count and last activity, message search, and the archived list leave those sessions out; loading by id, usage, budgets, and retention still include them. `mark_sessions_scheduled` hides the sessions of runs made before the column existed. A task with no project runs through `create_scheduled_chat_session`, which makes a hidden scheduled chat in the chat workspace, so `ScheduleDraft::validate_for_run` no longer requires a project; a task from a template needs none either (D95): it runs as a chat, and the prompt tells the agent to say when a source is unavailable.
