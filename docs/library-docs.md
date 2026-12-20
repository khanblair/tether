# Library docs

Status: draft 0.3, 03 Dec 2026. Only libraries listed here may be used. Exact versions are pinned in `core/Cargo.lock` and `android/gradle/libs.versions.toml`; the Version column gives the series or the requirement in the manifest. A row marked "Not used yet" is approved but has no code today.

## 1. Rules for adding a library

A new library needs a pull request that adds its row to this doc, and meets all of these:

1. It solves a problem we have now, not one we might have.
2. Writing it ourselves would take more than a day, or would be security-sensitive (crypto, parsing untrusted formats).
3. It had a release or meaningful commit in the last 12 months, or is stable and widely used.
4. License is MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, or OFL (fonts). No GPL, LGPL, or AGPL in the app. `cargo-deny` enforces this for Rust.
5. It adds no analytics, ads, or network calls of its own.
6. Its size cost is stated in the PR: added APK bytes per ABI for Android, or added `.so` bytes for Rust.
7. It is not on the banned list in section 5.

AI agents do not add libraries. They propose them in the PR description and stop (code-standards.md section 13).

## 2. Rust core

Versions come from the workspace `[workspace.dependencies]` table in `core/Cargo.toml`. Crates use `workspace = true`, so one row covers every crate that uses the library.

### Runtime and networking

| Library | Version | Use | Reason |
|---|---|---|---|
| `tokio` | 1.x, features `sync`, `time`, `rt`, `macros`, `fs`, `io-util`, `process`, `net` | Async runtime, channels, timers, blocking pool, child processes for stdio MCP servers, the loopback listener for MCP OAuth sign-in | Standard; needed by reqwest and our actors |
| `tokio-util` | 0.7.x | Cancellation tokens, codecs | Clean turn interruption |
| `tokio-tungstenite` | 0.30, features `connect` and `rustls-tls-webpki-roots`, default features off, in `tether-connectors` only | The Discord Gateway WebSocket | Discord has no polling for new direct messages (D78). It uses the same bundled root certificates as `reqwest`, so it needs no Android trust store call |
| `futures-util` | 0.3, features `std` and `sink`, default features off, in `tether-connectors` only | Splits and drives the Discord WebSocket stream and sink | Needed by `tokio-tungstenite`'s stream API |
| `reqwest` | 0.12.x, features `rustls-tls`, `stream`, `json`; default features off | All HTTP | One client for providers, GitHub, MCP, downloads |
| `webpki-roots` | 1.0.12, transitive through reqwest's `rustls-tls` feature | Bundled Mozilla root certificates for provider, GitHub API, and `web_fetch` calls | The core reads its own roots and not the Android trust store, so behavior is the same on every device. Not a direct dependency |
| `rustls-platform-verifier` | 0.7.1, direct in `tether-ffi` for Android only, also transitive through `gix-transport` (reqwest 0.13) | Certificate checks for git over HTTPS | It reads the Android trust store, so it needs an init call on Android. `tls_android.rs` makes that call at start. Not yet run on a device |
| `jni` | 0.22, direct in `tether-ffi` for Android only | The one JNI export, `Java_app_tether_core_TlsInit_nativeInit`, that initializes the verifier | UniFFI does not carry an Android `Context`, and the verifier needs one. `tether-ffi` already has its own lint table that allows the `unsafe` attribute these exports use |
| `org.rustls:rustls-platform-verifier` (Android AAR) | 0.2.0, `android/core-bridge` | The Kotlin component the verifier calls into on Android | Must match the `rustls-platform-verifier-android` version in `core/Cargo.lock`; CI checks it. It is published as a Maven archive on GitHub, not on Maven Central, so `settings.gradle.kts` adds that repository for the `org.rustls` group only |
| `url` | Not a direct dependency yet | URL parsing is done inside reqwest today | Add a direct row if a crate needs URL types (for example for `web_fetch` or MCP) |

### Data and serialization

| Library | Version | Use | Reason |
|---|---|---|---|
| `serde`, `serde_json` | 1.x | All JSON | Standard |
| `toml` | 1.x | `.tether/config.toml` and other TOML files read by the core | Standard TOML parser |
| `schemars` | Not used yet | Generate tool JSON schemas from Rust types | Schemas and code cannot drift |
| `jsonschema` | Not used yet | Validate model-supplied tool arguments | Models send malformed arguments; reject early |
| `ulid` | 1.2 | IDs | Sortable, text-friendly |
| `thiserror` | 2.x | Error enums | Clear typed errors |
| `jiff` | 0.2.46 | IANA time-zone recurrence for scheduled tasks | Keeps daily and weekly wall-clock times correct across daylight saving changes; used by `tether-schedules` |

### Storage, archives, and files

| Library | Version | Use | Reason |
|---|---|---|---|
| `rusqlite` | 0.43, feature `bundled` | SQLite | Bundled SQLite gives the same version on every device |
| `zeroize` | 1.x | Wipe secret bytes when they are dropped | The standard way to clear memory so the compiler cannot optimize it away. Added by P1-03; the owner approves it when merging that pull request (code-standards 13.4) |
| `blake3` | 1.8.7 | Blob hashing, and content hashes for the vault index and memory files | Fast content addressing |
| `chacha20poly1305` | 0.10, feature `stream` | Authenticated encryption of backup files with the STREAM construction | Encryption of user data is security-sensitive, so it uses an audited RustCrypto implementation and not our own framing. The STREAM mode detects a changed, reordered, or cut-off backup. Pure Rust, small. Added by P12-21; the owner approves it when merging that pull request (code-standards 13.4) |
| `argon2` | 0.5, no default features, feature `alloc` | Turns the backup passphrase into a key (Argon2id) | The memory-hard function recommended for passwords, so a stolen backup is slow to guess against. Added by P12-21 with `chacha20poly1305` |
| `zstd` | 0.14.4 | Blob compression | Good ratio and speed on phones |
| `zip` | 9, feature `deflate` only | ZIP files for project archives, artifact exports, and in-app backups | Standard ZIP reader and writer; only the deflate codec is built |
| `tempfile` | 3.x | Atomic checkpoint file restore and temporary test workspaces | Creates a private temporary file beside each restore target before replacement |
| `ignore` | 0.4 | Walk files with `.gitignore` rules | From ripgrep; fast and correct |
| `globset` | Not used yet | Glob tool | Same family as `ignore` |
| `grep-searcher`, `grep-regex` | Not used yet | Grep tool | ripgrep's engine as a library |
| `notify` | Not used yet | File watcher for the index | Cross-platform watcher |
| `similar` | 3 | Diffs and hunks | Clean API for unified diffs; used by `tether-ci` and `tether-quality` |

### Git and GitHub

| Library | Version | Use | Reason |
|---|---|---|---|
| `gix` (gitoxide) | 0.90, features for blocking HTTP transport with reqwest and rustls, plus `status`, `blob-diff`, `worktree-mutation`, `index`, `dirwalk`, and `merge` | Clone, status, diff, commit, push | Pure Rust; no C library to cross-compile |

GitHub REST and GraphQL calls use `reqwest` directly with typed request and response structs. No GitHub SDK crate.

### Execution

| Library | Version | Use | Reason |
|---|---|---|---|
| `wasmtime` | 51, default features off, features `runtime` and `cranelift` | Sandbox engine | Mature, epoch interruption, AOT precompile, interpreter mode for iOS. Upgrade quarterly |
| `wasmtime-wasi` | 51, feature `p1` | WASI for sandbox runs | Matches the engine |
| `tar` | 0.4.x | Extract root filesystem and packs | Standard |
| `flate2` | 1.x | Gzip for the Alpine tarball | Standard |
| `ed25519-dalek` | 3, default features off | Verify manifest signatures | Audited, pure Rust |
| `sha2` | 0.11 | Verify download hashes; the PKCE S256 challenge for MCP OAuth in `tether-mcp` | Matches published Alpine checksums |
| `portable-pty` | 0.9 | Pseudo-terminal for the Linux shell in `tether-linux` | Runs the shell on a real PTY |
| `rustix` | 1.1, default features off, features `std` and `process` | Kill the process group of a cancelled or timed-out Linux command (`kill_process_group`) in `tether-linux` | A safe wrapper over the syscall, so `unsafe_code = "forbid"` still holds. Android has no `/bin/kill`, so spawning it left the children running. Already in the build through `tempfile` and `wasmtime`, so it adds no new package |
| `getrandom` | 0.4 | Pairing codes and approval tokens in `tether-connectors` (`random_string`); the PKCE verifier, the `state` value, and sign-in ids for MCP OAuth | The operating system random source. A call that fails returns `None`, so no code or token is ever made from a weak source. Already in the build through `rand`, `zip`, and `gix-utils`, so it adds no new package |
| `vt100` | Not used yet | Parse terminal output for the `/linux` shell | Rendering stays portable to iOS. Today the Android app uses its own Kotlin terminal emulator |

### Quality and text

| Library | Version | Use | Reason |
|---|---|---|---|
| `tree-sitter` | 0.27 | Parsing for the quality gate and highlighting | Fast, incremental, many grammars |
| `tree-sitter-highlight` | 0.27 | Syntax highlighting spans for the UI | One highlighter for Android and iOS |
| Grammar crates (`tree-sitter-python`, `-javascript`, `-typescript`, `-rust`, `-go`, `-kotlin-ng`, `-java`, `-swift`, `-c`, `-cpp`, `-ruby`, `-php`, `-html`, `-css`, `-json`, `-yaml`, `-toml-ng`, `-md`, `-bash`) | python 0.25, javascript 0.25, typescript 0.23, rust 0.24, go 0.25, kotlin-ng 1.1, java 0.23, swift 0.7, c 0.24, cpp 0.23, ruby 0.23, php 0.25, html 0.23, css 0.25, json 0.24, yaml 0.7, toml-ng 0.7, md 0.5, bash 0.25 | Languages listed in architecture.md | Each is built for the pinned `tree-sitter` ABI. Upgrade them together |
| `pulldown-cmark` | Not used yet | Parse Markdown into blocks sent to the UI | Android and iOS render the same structure |
| `regex` | 1.x | Slop patterns, failure parsing, tool path checks | Standard |
| `html2text` | 0.16 | Readable text for `web_fetch` (`tether-connectors`) | Small, no browser engine |

### Observability and FFI

| Library | Version | Use | Reason |
|---|---|---|---|
| `tracing`, `tracing-subscriber`, `tracing-appender` | Not used yet. `tracing` appears only inside Cargo.lock, through other crates | Structured logs | Logs today are written by `tether-ffi/src/logging.rs`: redacted, size-rotated, and safe to share. Add these rows as direct dependencies only if the custom writer stops being enough |
| `uniffi` | 0.32 (proc-macro and library mode; the `cli` feature only for the `uniffi-bindgen` binary) | Kotlin bindings now, Swift later | Decision D3 |

### Dev and test only

| Library | Use |
|---|---|
| `wat` 1 | Turns WAT text into Wasm bytes for `tether-sandbox` tests and the cold-start benchmark |
| `tempfile` | Temporary folders and files in tests (see the storage table) |
| `rusqlite` (dev) | Store and engine tests use the same bundled SQLite |
| `criterion` | Not used. The cold-start benchmark is `core/crates/tether-sandbox/benches/cold_start.rs`, built with `harness = false` |
| `proptest` | Not used yet. Planned for property tests of the path guard and edit tools |
| `insta` | Not used yet. Planned for snapshot tests of prompt assembly and diff output |
| `wiremock` | Not used yet. Planned for HTTP mocks of GitHub and MCP |

## 3. Android

Versions come from `android/gradle/libs.versions.toml`, which the app, `core-bridge`, `designsystem`, and the build-logic plugins all read.

| Library | Version | Use | Reason |
|---|---|---|---|
| Jetpack Compose BOM | 2026.09.00 | All UI, Material 3, animation core, and the debug-only UI tooling | Decision D2 |
| Material 3 (Compose) | From BOM | Base components we restyle with tokens | Accessibility and input behavior done right |
| Navigation Compose | 2.10.2. Routes are string routes with `navArgument` arguments (`nav/Route.kt`); type-safe routes need kotlinx-serialization and are not used yet | Navigation | Official |
| Lifecycle (`viewmodel-compose`, `runtime-compose`) | 2.11.0 | ViewModels, `collectAsStateWithLifecycle` | Official |
| Hilt and `hilt-navigation-compose` | Not used yet. P0 uses a hand-wired `AppModule` | Dependency injection | Compile-time checked |
| kotlinx-coroutines | 1.11.0 | Async; `SharedFlow` for core events | Standard |
| kotlinx-serialization-json | Not used yet | Navigation arguments and small UI-side data | Official; no reflection |
| DataStore Preferences | Not used yet. Today UI-only settings use platform SharedPreferences through `settings/SettingsStore.kt` (with `androidx.core` `edit`) | UI-only preferences (theme override, onboarding seen) | Everything else lives in the core |
| JNA (`@aar`) | 5.19.1 | Runtime for UniFFI Kotlin bindings (`core-bridge`) | Required by UniFFI |
| AndroidX Biometric | Not used. `MainActivity` uses the platform `android.hardware.biometrics.BiometricPrompt`, which covers minSdk 29; add this library only if a feature needs what the platform API lacks | Official |
| AndroidX Core and Activity Compose | Core 1.19.1, Activity 1.13.0 | `NotificationCompat`, `ServiceCompat`, edge-to-edge | Official |
| AndroidX ProfileInstaller | Not used yet | Baseline profiles for startup | Cold start budget |
| Android System WebView (platform `android.webkit`) | Platform | The Preview screen only, to show the user's own project pages. Never for core screens. JavaScript on, no JavaScript interface, file and content access off, every request answered by the app (decision D40) | The only way to render a page; the rules are in `docs/specs/preview.md` |

PRoot is the D42 exception to the no-GPL app-library rule. The full flavor
ships the Termux PRoot source at commit
`c0b2d098469a64a88c0a7e240b1a1dc252988cdb`, with the patch and build details
in `third_party/proot/`. The binaries are arm64-only and are extracted to
`nativeLibraryDir`.

Fonts: IBM Plex Sans (Regular, Medium, SemiBold) and IBM Plex Mono (Regular, Medium), SIL Open Font License, bundled in `designsystem/src/main/res/font/` with the license in `designsystem/FONTS-LICENSE.txt`.

Icons: Lucide (ISC), converted to Compose `ImageVector`s in `designsystem/` (for example `ToolIcons.kt`). Only icons in use are converted.

### Build and quality tooling

| Tool | Version | Use |
|---|---|---|
| Android Gradle Plugin | 9.5.1 (built-in Kotlin) | Android builds |
| Kotlin and Compose compiler plugin | Kotlin 2.4.21 | Language and Compose |
| Gradle | 9.9.2, pinned with a checksum in the wrapper | Build |
| Rust toolchain | 1.99.1, with the Android targets (`rust-toolchain.toml`) | Rust builds and checks |
| detekt | 1.23.8 | Kotlin static analysis |
| ktlint-gradle | 14.2.0 | Kotlin formatting |
| cargo-ndk | 4.x (CI and `tools/setup.sh` install `^4`) | Rust to Android `.so` files |
| cargo-deny | Latest (`cargo install --locked`) | Rust licenses and advisories |
| pnpm | 11.4.0 (`packageManager` in `package.json`) | Node tooling install |
| Node.js | 22.18 or later (`engines` in `package.json`) | Token generator, icon export, docs site |
| marked | 18.x (`^18.2.1`, dev only) | Docs site: Markdown to HTML (Node, dev only) |
| `@resvg/resvg-js` | 2.x (`^2.6.2`, dev only) | Icon export: SVG to PNG (Node, dev only) |
| `regex`, `serde`, `toml` | 1, 1, 1.2 | `tools/slop-lint` only |

### Android test only

| Library | Use |
|---|---|
| JUnit 4 (4.13.2) | Unit and instrumented test runner (Compose testing requires it) |
| AndroidX Test (`ext:junit` 1.3.0, `runner` 1.7.0) | Instrumented tests; `NativeLibraryTest` runs on a device or emulator |
| kotlinx-coroutines-test (1.11.0) | Test dispatchers |
| `org.json:json` (20250517, test only) | Real JSON parsing in JVM unit tests; the Android stub throws "not mocked". Never in the app, which uses the platform `org.json` |
| Turbine | Not used yet. Testing `Flow`s |
| Compose UI Test (`ui-test-junit4`, `ui-test-manifest`, versions from the Compose BOM) | `designsystem` screenshot tests only. Other UI tests: not used yet |
| Robolectric (4.18.1) and Roborazzi (1.81.0) | `designsystem` screenshot tests on the JVM (P1-19). Reference images live in `android/designsystem/src/test/screenshots/`. `just screenshots-record` rewrites them, and `verifyRoborazziDebug` (CI and `just test-android`) compares against them. Robolectric needs `@GraphicsMode(GraphicsMode.Mode.NATIVE)` and `@Config(sdk = [36])` on a test class. A look change that is intended needs a record run and a PR line that says so |
| AndroidX Macrobenchmark | Not used yet. Startup and scroll benchmarks |
| MockK | Not used yet. Only for platform classes that cannot be faked otherwise |

## 4. Usage notes and gotchas

- **reqwest:** one shared `Client` in the engine, created with timeouts (connect 10 s, read 120 s for streams). Never create a client per request; it defeats connection reuse. Build it with `tether_providers::http_client()`: it refuses plain HTTP and never follows a redirect, because reqwest forwards custom headers such as `x-api-key` to the redirect target.
- **SSE streams:** providers split events across TCP chunks and sometimes send comments or empty lines. `tether-providers/sse.rs` handles this; do not parse SSE elsewhere.
- **rusqlite:** bundled SQLite compiles C code, so Android cross-checks go through `cargo ndk` (CI does this). One write connection owned by the store, used from a blocking thread. Read connections may run in parallel thanks to WAL. Never hold a transaction across an `.await`.
- **gix:** feature flags are fine-grained; enable only what we use. Push over HTTPS uses our credential callback with the GitHub token; never embed the token in the URL (it would land in config and logs).
- **wasmtime:** create one `Engine` per process. Precompiled `.cwasm` files are only valid for the same Wasmtime version and engine config; the cache key includes both. Use epoch interruption for time limits, not fuel (fuel is slower).
- **WASI mounts:** preopen only `/workspace` and a per-run temp dir. Do not inherit the host environment.
- **Stdio MCP servers:** the core starts them with `tokio::process`. The user confirms the exact command line before the core runs it, and the env values are secrets.
- **PRoot binaries:** must be named `lib*.so` and placed in the `full` flavor's `jniLibs`. `android.packaging.jniLibs.useLegacyPackaging = true` in `android/app/build.gradle.kts` makes Android extract them to `nativeLibraryDir`, the only place an app may execute files from on Android 10+. AGP 9.5.1 rejects `extractNativeLibs` in a manifest and has no per-variant switch, so the play flavor extracts its libraries too.
- **tree-sitter:** grammars must match the core library ABI version. Upgrade the core and all grammars in one PR.
- **UniFFI:** callback interfaces are called from Rust threads. Kotlin implementations must be thread-safe and must not touch UI directly.
- **JNA and R8:** keep rules in `core-bridge/consumer-rules.pro` (and `app/proguard-rules.pro`) are required or release builds crash at first core call.
- **Compose and streaming text:** append-only text should be a single `AnnotatedString` per block, updated in place; do not create a new list item per delta.
- **Material 3:** use its components for behavior (text fields, sheets, menus), but colors, shapes, and type always come from Tether tokens, never `MaterialTheme` defaults. `TetherTheme` switches dynamic color off; do not turn it on.
- **Convention plugins:** `cargo ndk` must be on the Gradle process `PATH`. `CargoNdkTask` runs `~/.cargo/bin/cargo` by its absolute path and adds `~/.cargo/bin` to the child PATH, so builds from Android Studio work without a login shell. Gradle looks up the program on its own PATH, not on the PATH set for the child, so the absolute path matters.

## 5. Banned libraries

| Banned | Why | Use instead |
|---|---|---|
| OkHttp, Retrofit, Ktor client in the app | Network logic belongs in the core | `reqwest` in Rust |
| Gson, Moshi | Reflection, duplicates kotlinx-serialization | kotlinx-serialization |
| LiveData | Lifecycle-coupled and legacy for this stack | `StateFlow` |
| RxJava | Second async model | Coroutines and `Flow` |
| Room | Second database | SQLite in the core |
| AndroidX Security Crypto (`EncryptedSharedPreferences`) | Deprecated | Keystore wrapping through `SecretsPlatform` |
| `git2` / libgit2 | C dependency, cross-compile pain | `gix` |
| `openssl`, `native-tls` | C dependency, inconsistent on Android | `rustls` |
| `anyhow` in library crates | Erases error types at boundaries | `thiserror` |
| `lazy_static`, `once_cell` | Replaced by the standard library | `std::sync::LazyLock`, `OnceLock` |
| Firebase Analytics, Crashlytics, any analytics SDK | No data leaves the device without consent (Q3) | Local crash log export |
| Termux packages or its app code | GPL licensing; we own the Linux layer. The one exception is the source of the `termux/proot` fork, built by us with our patches (D42) | Our PRoot build and Alpine |
| Accompanist modules with official replacements | Deprecated | Official AndroidX APIs |
| Compose Multiplatform for app UI | Conflicts with decision D2 | Jetpack Compose now, SwiftUI later |
| Any WebView-based UI for core screens | Slow, inconsistent. The Preview screen is the one allowed WebView (D40) | Compose |

## 6. Open library decisions

| Area | Options | Leaning | Decide by |
|---|---|---|---|
| Logcat output from `tracing` | `paranoid-android`, a small custom layer over `android_log-sys` | Custom layer if the crate is unmaintained | P1 (the core has no logging yet) |
| Charts for `/cost` | Vico, custom Canvas | Custom Canvas (two chart types only) | P9 |
| Python runtime pack source | CPython official WASI builds, a community WASI distribution | Official CPython WASI build | P5 |
| JavaScript in the sandbox | QuickJS (WASI build), a Node-compatible WASI runtime | QuickJS now; revisit when a stable Node-compatible option exists | P5 |
| HTML to text | `html2text`, a readability port | `html2text`; add readability if fetch results are noisy | P9 |
| MCP client | Write our own, official Rust MCP SDK | Official Rust SDK if it supports Streamable HTTP client without extra runtimes | P9 |
| Vault Markdown and YAML frontmatter parsing | `pulldown-cmark` with a maintained YAML crate; a small hand-written parser | `pulldown-cmark` for Markdown, a small frontmatter reader, own wikilink parser | P11 |
| Skill static scan | Pattern rules shared with `tether-quality`, a dedicated scanner | Pattern rules in `tether-quality` data files | P11 |
