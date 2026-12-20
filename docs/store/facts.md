# Store facts

Facts about the app that the Google Play listing, the privacy policy, and the Data safety form depend on. Each row names the file and symbol that shows it. Checked against the code on 2026-12-03 on branch `feat/close-gaps`.

Status values:
- **verified**: read in the code today.
- **verified (docs)**: the code path was found, but the detail comes from a doc in `docs/`. Re-check before the Play submission.
- **unverified**: not confirmed. Do not state it in the listing or the forms until it is.
- **corrected**: the earlier draft was wrong. The row now shows the code as it is.

Paths are relative to the repo root. A short path such as `session/CameraCapture.kt` means `android/app/src/main/kotlin/app/tether/session/CameraCapture.kt`. A `res/...` path means `android/app/src/main/res/...`. Flavor code is in `android/app/src/play/` and `android/app/src/full/`.

## Corrections made on 2026-12-03

- F8: the foreground service permissions are in the main manifest, so both builds have them. The full manifest only repeats them.
- P5: `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` is not declared in any manifest. The row is removed.
- S11: logs are written now. The file is `files/logs/tether.log`.
- B7: an in-app backup UI exists, with an optional passphrase and a "Include chat history" switch.
- N11: the update check runs only in the `full` build. The `play` build makes no GitHub request for updates.
- TLS (N9): the core is not one TLS stack. See the note under section 1.6.
- N10: the skill download check is in `skills_install/download.rs`.
- Images and web search are now in the data flows (M4, N2 to N6, N13).
- X2: the Onboarding screen does not set `FLAG_SECURE`. Only the key reveal does.
- X6 (new): the optional screen capture switch exists.

---

## 1.1 Identity and flavors

| # | Fact | Evidence | Status |
|---|---|---|---|
| F1 | Kotlin namespace is `app.tether`. Play application ID is `io.github.khanblair.tether`. | `android/app/build.gradle.kts`: `namespace`, `applicationId` | verified |
| F2 | The `full` flavor adds the suffix `.full`, so it installs next to the Play build. | `build.gradle.kts`: `applicationIdSuffix` in `create("full")` | verified |
| F3 | Two flavors in the `distribution` dimension: `play` (Google Play) and `full` (GitHub Releases, all features). | `build.gradle.kts`: `productFlavors` | verified |
| F4 | Play build has Linux mode off. `linuxSupported = false`, no pack or rootfs manifest URL. | `android/app/src/play/kotlin/app/tether/linux/LinuxSetupFactory.kt`: `PlayLinuxSetup` | verified |
| F5 | Full build only: `libproot.so` and `libproot-loader.so` for arm64-v8a. The Play flavor has no `jniLibs` folder, and its `configureAtStart` does nothing. | `android/app/src/full/jniLibs/arm64-v8a/`; `android/app/src/play/kotlin/app/tether/linux/LinuxSetupFactory.kt` | verified |
| F6 | Play build: shared-folder workspaces are off. `sharedFolderAllowed = false`, all-files access is always false, and the settings link does nothing. | `android/app/src/play/kotlin/app/tether/workspace/WorkspaceCapabilitiesFactory.kt`: `PlayWorkspaceCapabilities` | verified |
| F6a | Whether a project can be created in a folder the user picks, in the Play build. | The folder picker for the vault is `memory/VaultSyncScreen.kt` (`OpenDocumentTree`). The workspace picker was not traced. | unverified |
| F7 | Play build never installs an APK. Its install call fails with `InstallFailure.Blocked`. The store link opens `market://details?id=...`, then the Play web page. | `android/app/src/play/kotlin/app/tether/updates/UpdateInstallerFactory.kt`: `StoreLinkUpdateInstaller` | verified |
| F8 | Full build adds `REQUEST_INSTALL_PACKAGES` and `MANAGE_EXTERNAL_STORAGE`. `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_SPECIAL_USE` are in the main manifest, so both builds have them. The full manifest also declares `LinuxSessionService`. | `android/app/src/full/AndroidManifest.xml`; `android/app/src/main/AndroidManifest.xml` | corrected |
| F9 | Full build downloads the Alpine rootfs from `https://github.com/khanblair/tether/releases/download/rootfs-3.22.2/manifest.json`. The manifest is checked against the public Ed25519 key in `linux_rootfs_key_hex`. | `android/app/src/full/res/values/linux.xml`; `core/crates/tether-ffi/src/executors_download.rs` | verified |
| F10 | ABI filter is `arm64-v8a` and `x86_64`. | `build.gradle.kts`: `ndk.abiFilters` | verified |
| F11 | Minimum SDK is API 29 (Android 10). | `android/build-logic/src/main/kotlin/AndroidCommon.kt`: `MIN_SDK = 29` | verified |
| F12 | Target SDK is API 36. Compile SDK is API 37. | `AndroidCommon.kt`: `TARGET_SDK = 36`, `COMPILE_SDK = 37` | verified |
| F13 | Release build is minified and shrunk. | `build.gradle.kts`: `release` build type, `isMinifyEnabled`, `isShrinkResources` | verified |
| F14 | Play build makes no automatic or manual update check, and shows no update banner. The app does not call GitHub for updates in this build. | `android/app/src/play/kotlin/app/tether/updates/UpdatePolicyFactory.kt`: `PlayUpdatePolicy`; `TetherApp.kt`: `automaticChecksEnabled` gate; `updates/AboutScreen.kt`: `if (!state.playStoreUpdates) controller.checkNow()` | verified |

## 1.2 Permissions

Declared in `android/app/src/main/AndroidManifest.xml`. This file is the only manifest for the Play build. The full build adds the rows marked "full only".

| # | Permission | Evidence | What it is used for |
|---|---|---|---|
| P1 | `INTERNET` | main manifest | Calls to the model provider, GitHub, MCP servers the user adds, and public web pages the agent fetches. |
| P2 | `ACCESS_NETWORK_STATE` | main manifest; `session/ConnectivitySource.kt`; `platform/NetworkMonitor.kt` | Shows online or offline, and pauses runs while offline. |
| P3 | `USE_BIOMETRIC` | main manifest; `MainActivity.authenticateForKeyReveal`; callers in `providers/ProviderDetailScreen.kt`, `nav/SettingsAreaRoutes.kt`, `session/SessionSheetHost.kt` | Checks the user before a saved key is shown, before a session switches to Bypass mode, and for the optional app lock (`settings/PrivacyScreen.kt`). |
| P4 | `POST_NOTIFICATIONS` | main manifest; `MainActivity.requestNotificationsOnFirstRun`; `settings/NotificationChannels.kt` (checks the permission before posting) | Approval requests and run status. Optional. A denial does not block runs. |
| P5 | `RECORD_AUDIO` | main manifest; `session/voice/VoiceSheetHost.kt`; `session/voice/AndroidVoiceRecognizer.kt` | Voice input in the composer. See M1. The runtime request site was not traced. |
| P6 | `RECEIVE_BOOT_COMPLETED` | main manifest; `scheduleplatform/ScheduleReceivers.kt` (boot, time zone, and time-set actions) | Re-arms scheduled tasks after a reboot or a clock change. |
| P7 | `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_SPECIAL_USE` | main manifest; `platform/AgentRunService.kt`; `scheduleplatform/ScheduleRunService.kt` | Keeps a long agent run going while the screen is off. Subtypes: `interactive-local-agent-run` and `user-scheduled-local-agent-task`. |
| P8 | `<queries>` for `android.speech.RecognitionService` | main manifest | Lets the app find the speech recognizer. This is not a permission. |
| P9 | No camera permission. Photos come from the system camera app through a FileProvider, in the cache folder `camera/`. | main manifest (no `CAMERA`); `res/xml/camera_paths.xml`; `session/CameraCapture.kt` | Image attachments. |
| P10 | No location, contacts, calendar, storage (read or write), advertising ID, or account permissions in any manifest. | main manifest and full manifest, both read in full | none |
| P11 | Full only: `REQUEST_INSTALL_PACKAGES` and `MANAGE_EXTERNAL_STORAGE`. | `android/app/src/full/AndroidManifest.xml` | Full build only. Not in the Play build. |

Removed: `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` is not declared in any manifest. The battery screen (`readiness/BatterySettings.kt`) opens the OEM battery guide pages, then `ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS` (the system list), then the app details page. The user decides.

## 1.3 Components

Declared in `android/app/src/main/AndroidManifest.xml` and `android/app/src/full/AndroidManifest.xml`.

| # | Component | Exported | Evidence | Notes |
|---|---|---|---|---|
| C1 | `MainActivity` | yes (launcher) | main manifest | Also accepts `ACTION_SEND` (text/plain and any type) and `ACTION_SEND_MULTIPLE` from other apps. The share is read in `share/ShareInbox.kt`, then a project picker opens. |
| C2 | `ScheduleSystemReceiver` | yes | main manifest; `scheduleplatform/ScheduleReceivers.kt` | Only boot, time-zone, and time-set broadcasts. |
| C3 | `ScheduleAlarmReceiver` | no | main manifest; `scheduleplatform/ScheduleReceivers.kt` | |
| C4 | `ApprovalActionReceiver` | no | main manifest; `platform/ApprovalNotifications.kt` | |
| C5 | `AgentRunService`, `ScheduleRunService` | no | main manifest; `platform/AgentRunService.kt`; `scheduleplatform/ScheduleRunService.kt` | Foreground services. |
| C6 | `FileProvider` | no, with `grantUriPermissions` | main manifest; `res/xml/camera_paths.xml` | Camera photo only. |
| C7 | `LinuxSessionService` | no | `android/app/src/full/AndroidManifest.xml` | Full build only. |

Only `MainActivity` and `ScheduleSystemReceiver` are exported.

## 1.4 Backup and network security

| # | Fact | Evidence | Status |
|---|---|---|---|
| B1 | `android:allowBackup="false"`. | main manifest, `<application>` | verified |
| B2 | Cloud backup (Android 12 and later) excludes every domain. Device-to-device transfer excludes every domain. | `res/xml/data_extraction_rules.xml` | verified |
| B3 | Android 11 and earlier: full backup excludes every domain. | `res/xml/backup_rules.xml` | verified |
| B4 | Cleartext traffic is not permitted. Only `127.0.0.1` allows it (the local preview server). | `res/xml/network_security_config.xml` | verified |
| B5 | Every outbound URL in the core uses `https://`. The `http://` strings found are in tests, or they are the local `127.0.0.1` address. | grep of `core/crates` (non-test files) | verified |
| B6 | In-app backup. The core `create_backup` takes an optional passphrase. With a passphrase the file is encrypted with Argon2id and ChaCha20-Poly1305. | `core/crates/tether-ffi/src/backup.rs`; `core/crates/tether-backup/src/crypt.rs` | verified (encryption). The claim that keys are left out of the backup: verified (docs) only. |
| B7 | The in-app backup has a Kotlin caller and a UI. The user can protect it with a passphrase, and can include or leave out chat history. The file is written to a place the user picks (`CreateDocument`). A restore runs at app start (`restoreAtStart`), and its outcome shows as a banner on Home. | `storage/backup/BackupCreateViewModel.kt` (`includeHistory`, `passphrase`); `storage/backup/BackupCreateCard.kt` (`CreateDocument`); `storage/backup/CoreBackupGateway.kt`; `di/BackupWiring.kt`; `res/values/strings_backup.xml`; `home/DashboardScreen.kt` (restore banner) | corrected |

Note on TLS (not a row in the table): reqwest 0.12 (`core/Cargo.toml`, feature `rustls-tls`) uses the bundled Mozilla roots (webpki roots). It does not use the Android trust store. Provider calls, GitHub API calls, and web fetches use this client. Git over HTTPS (clone, fetch, push) goes through `gix`, which uses reqwest 0.13 with `rustls-platform-verifier` (feature `blocking-http-transport-reqwest-rust-tls`). That verifier checks certificates against the Android trust store, and `TetherApp` initializes it at start (`TlsInit`, `core/crates/tether-ffi/src/tls_android.rs`). Confirmed in `core/Cargo.lock`, the crate feature files, and the Android target compile. Behavior on a device: unverified.

## 1.5 What is stored on the phone, and where

| # | Data | Where | Evidence | Encryption and status |
|---|---|---|---|---|
| S1 | Chat sessions, messages, tool calls, cost rows, project rows, search index | `databases/tether.db` (app data, outside `files/`) | `TetherApp.recoverInterruptedTurns` (`getDatabasePath("tether.db")`); WAL mode: verified (docs) | Plain SQLite. Not encrypted by the app. Android file-based encryption applies. |
| S2 | Provider API keys and the GitHub token | `files/secrets/<ref>.bin`: AES-256-GCM, key in the Android Keystore (StrongBox if the device has it). Header `TSEC`. | `android/core-bridge/src/main/kotlin/app/tether/core/KeystoreSecretsPlatform.kt`; `core/crates/tether-secrets/src/store.rs` (`MAGIC`) | Keystore-wrapped. Keys are not written in plain text. |
| S3 | Project files and `.git` | `files/workspaces/<slug>-<ULID>/`, or a folder the user picks (full build only, F6) | verified (docs) for the path | Plain files. |
| S4 | Checkpoint snapshots (Rewind data) | `files/blobs/`, zstd, deduplicated | verified (docs) | Plain. |
| S5 | Agent memory and user profile | `files/memory/MEMORY.md`, `USER.md` | verified (docs) | Plain. |
| S6 | Vault notes (Markdown) | `files/memory/vault/` | verified (docs) | Plain. The user can sync the vault with a folder they pick (`memory/VaultSyncScreen.kt`). |
| S7 | Skills | `files/skills/` | verified (docs) | Plain. |
| S8 | Crash report (the last one only) | `files/crash/last.txt` | `settings/SettingsDeps.kt` (`crashReport`); `crash/CrashStore.kt` (`FILE_NAME = "last.txt"`); `crash/CrashRecorder.kt` | Plain. Never uploaded (N1). |
| S9 | Update download cache (the Play build never downloads one) | `cache/updates/` | `updates/UpdateStore.kt` (`FILE = "updates"`); size cap: verified (docs) | Plain. |
| S10 | Camera photos waiting to attach | `cache/camera/` | `res/xml/camera_paths.xml` (`cache-path name="camera"`) | Plain. Android may clear the cache. |
| S11 | Logs | `files/logs/tether.log`, written by the core. Redacted: the logger registers the saved keys and the GitHub token as secrets to remove. Android logcat gets short messages too (for example `Log.w("Tether", ...)` in `TetherApp.kt`). | `di/LoggingWiring.kt` (`initLogging(filesDir/logs)`); `core/crates/tether-ffi/src/logging.rs` (`tether.log`, `register_secret`, `RedactingWriter`); "Export logs" is in the Storage screen (`settings/DataScreen.kt`, `LogsExportSection`) | corrected. "Holds no file contents": unverified (not traced line by line). |
| S12 | Provider model catalog | inside `tether.db` | verified (docs) | Plain. |
| S13 | Exports and imports (zip, Markdown, vault, logs) | Where the user chooses, through the system file picker (`CreateDocument`, `OpenDocument`, `OpenDocumentTree`) | `session/ExportMarkdown.kt`; `storage/archive/ArchiveToFileSheet.kt`; `memory/VaultSyncScreen.kt`; `settings/LogsExport.kt` (`tether-logs.txt`); `storage/backup/BackupCreateCard.kt` | Plain. The user picks the location. Copies outside the app stay until the user deletes them. |

## 1.6 Network destinations (what leaves the device)

No Tether server exists (`docs/project-overview.md`, decision D6). Each row is a call the app or core makes.

| # | Destination | Trigger | What is sent | Evidence |
|---|---|---|---|---|
| N1 | Crash handler | none | Nothing. The handler writes a local file and calls the previous handler. No upload code. | `crash/CrashRecorder.kt`; no upload code found in `app/tether` or `core/crates` |
| N2 | `https://api.anthropic.com` | A turn is sent, models are listed, a key is checked | Prompt, project instructions, tool results, file content the agent read, and images (only when the model accepts images). `x-api-key` header. | `core/crates/tether-providers/src/anthropic/mod.rs` (`DEFAULT_BASE_URL`); `anthropic/models.rs` (header); `core/crates/tether-engine/src/provider_connection.rs` |
| N3 | `https://api.openai.com` | Same | Same. `Authorization: Bearer`. | `core/crates/tether-providers/src/openai/mod.rs` (`DEFAULT_BASE_URL`); `provider_connection.rs` (`/v1/models`) |
| N4 | `https://generativelanguage.googleapis.com` (Gemini) | Same | Same, with the provider key. | `core/crates/tether-providers/src/gemini/mod.rs` (`DEFAULT_BASE_URL`) |
| N5 | `https://api.deepseek.com` | Same | Same. Bearer token. | `core/crates/tether-providers/src/openai_compat/mod.rs` (`DEEPSEEK_BASE_URL`) |
| N6 | `https://openrouter.ai/api/v1` | Same | Same. Bearer token. Also a fixed GitHub project URL in the same file (use not traced). | `openai_compat/mod.rs` (`OPENROUTER_BASE_URL`); `tether-providers/src/catalog.rs` |
| N7 | `https://api.github.com` (REST and GraphQL) | Sign-in check, clone, create repository, pull request, Actions runs, push metadata | GitHub token as Bearer. Repository names, pull request text, workflow requests. | `core/crates/tether-vcs/src/github/mod.rs`; `tether-vcs/src/pat.rs` (token check); `tether-ci/src/client.rs`; `tether-engine/src/tool_loop/git_tools/github_api.rs` |
| N8 | `https://github.com/login/device/code`, `.../login/oauth/access_token`, `.../login/device` | Sign in with GitHub (device flow) | The public OAuth client ID (from the build variable `TETHER_GITHUB_CLIENT_ID`, not a secret) and the scopes. | `core/crates/tether-ffi/src/github.rs` (`DEVICE_FLOW_SCOPES`: `repo workflow gist read:org read:user user:email notifications`); `core/crates/tether-vcs/src/oauth.rs` |
| N9 | `https://github.com/...` (git over HTTPS) | Clone, fetch, push | Git credentials from the GitHub token, sent through git auth and not logged. TLS: see the note under section 1.4. | `core/crates/tether-engine/src/executors/run/git_auth.rs`; `core/Cargo.lock` |
| N10 | `https://codeload.github.com/...` | Install a skill from a GitHub URL the user typed | The request for the ZIP. Only `github.com` and `codeload.github.com` hosts are accepted. | `core/crates/tether-ffi/src/skills_install/download.rs` |
| N11 | `https://api.github.com/repos/khanblair/tether/releases/latest` | Full build only. A check at app start when 12 hours have passed, and when About opens. | App User-Agent `tether-updater`, an `Accept` header, and the device ABIs. Nothing personal. The release metadata comes back. | `core/crates/tether-engine/src/updates/release.rs`; `updates/mod.rs` (`api_base`); `updates/UpdatesController.kt` (`CHECK_INTERVAL_MS` = 12 hours); `TetherApp.kt`. corrected: the Play build makes no call (F14). |
| N12 | Any public `https://` URL the agent asks to fetch (`web_fetch`) | The agent calls the tool. Approval is needed outside Bypass mode (approval rule: verified (docs) only). | The URL and a GET request from the phone. Page text returns, is marked as untrusted, and goes to the model as a tool result. | `core/crates/tether-engine/src/tool_loop/mcp_tools/web.rs` |
| N13 | Provider-native web search | The user turns on web search for a session (a per-session switch, shown only when the model supports it) | The search query goes to the provider the user chose: Anthropic (`web_search_20250305`, some models), OpenAI (`web_search`), Gemini (`google_search`, `gemini-3` and later), or OpenRouter (`openrouter:web_search`, any model). Each provider's `supports_native_web_search` decides when the switch shows. Sources come back as a Citations message part. | `core/crates/tether-providers/src/{anthropic,openai,gemini,openai_compat}/request.rs` and `mod.rs`; `session/PlusSheet.kt` (`WebSearchToggle`); `session/TranscriptCitations.kt`; `session/SessionSettingsGateway.kt` (`webSearchSupported`) |
| N14 | MCP servers the user adds, over `https` only, with no user name or password in the URL | The agent calls an MCP tool | Tool arguments and context the agent sends. The server is the host the user typed. | `settings/mcp/McpValidation.kt` (`HTTPS_PREFIX`); `core/crates/tether-mcp/`; `core/crates/tether-engine/src/tool_loop/mcp_tools/manager.rs` |
| N15 | MCP stdio servers (run a command on the phone) | The user adds one, then tests it or refreshes its tools | The core returns the exact command line. The user must confirm it (`ConfirmationRequired`) before a test or refresh runs it. In the full build these run through the PRoot builder. | `core/crates/tether-ffi/src/mcp.rs` (`ConfirmationRequired`). Stdio detail: verified (docs) only. |
| N16 | Runtime packs (Wasm sandbox tools) | Setup | Nothing is downloaded in either flavor. Both `LinuxSetupFactory.kt` files set `packManifestUrl = null`, and `runtime_pack_key_hex` is empty in the full build. | `android/app/src/full/kotlin/app/tether/linux/LinuxSetupFactory.kt`; `android/app/src/play/kotlin/app/tether/linux/LinuxSetupFactory.kt` |
| N17 | Full build Linux rootfs | Linux mode setup, full build only, arm64 devices | Download only | `android/app/src/full/res/values/linux.xml` (F9) |
| N18 | Play store page | The update button in the Play build (About) | Opens the Play app, or the Play web page | `android/app/src/play/kotlin/app/tether/updates/UpdateInstallerFactory.kt` (`openStorePage`) |

Checks that found no outbound destination:
- No Firebase, Crashlytics, Sentry, Mixpanel, Amplitude, AdMob, or similar SDK in `android/app/src/main`, `android/app/build.gradle.kts`, or `android/gradle`.
- No `AD_ID` permission in the manifests.
- No analytics, telemetry, or report upload path in `android/app/src/main` or `core/crates` (the word "report" appears only in UI text for progress and reports).
- The core's `reqwest` 0.12 feature set is `rustls-tls`, `json`, `stream` (`core/Cargo.toml`).

## 1.7 Account system

No Tether account, no login, no Tether server (`docs/project-overview.md`, D6). The only sign-in is the user's own GitHub account, which is optional. The user signs in with GitHub's device flow (N8) or pastes a personal access token (`core/crates/tether-vcs/src/pat.rs`). A sign-out action exists in `settings/github/GithubAccountViewModel.kt` and `GitHubAccountCard.kt` (behavior not traced further).

## 1.8 Deletion

| # | Fact | Evidence | Status |
|---|---|---|---|
| D1 | "Delete all app data" (Storage screen, "Danger zone"). Opens a confirm sheet. The user types `delete`, then taps "Delete everything". It deletes Tether's private storage and the Keystore entries the app created, then closes the app. When some projects keep their files outside the app, the sheet has a switch, off by default, that deletes those folders first (`AppDataReset.reset`). | `storage/reset/DeleteAllDataSection.kt`; `res/values/strings_storage_reset.xml` (`storage_reset_required_word`, `storage_reset_confirm`, `storage_reset_closing`); `storage/reset/AndroidResetPieces.kt` | verified |
| D2 | What it removes, per the sheet text: projects in the app, chat history, Rewind data, memory, vault notes, skills, settings, and saved keys. It keeps: projects in a folder the user chose, GitHub repositories (remote), and any backup or ZIP the user saved. | `res/values/strings_storage_reset.xml` (`storage_reset_detail_removes`, `storage_reset_detail_keeps`) | verified |
| D3 | Per-project delete and cache clear exist. | `settings/DataScreen.kt` (exists); behavior not traced | verified (docs) |
| D4 | Uninstall removes the app-private files and the database. Removal of Keystore keys on uninstall: not confirmed. | Android behavior; not tested here | unverified |
| D5 | What a model provider or GitHub keeps, and for how long, is governed by that service. Tether cannot delete it. | none | by design |

## 1.9 Microphone, camera, images, sharing

| # | Fact | Evidence | Status |
|---|---|---|---|
| M1 | Voice input uses Android's speech recognizer (`RecognizerIntent.ACTION_RECOGNIZE_SPEECH`, free-form, partial results on). Tether does not record audio or upload it. Whether the system recognizer sends audio to a cloud service depends on the device and its speech service. | `session/voice/AndroidVoiceRecognizer.kt` | Tether side: verified. Recognizer network path: unverified. |
| M2 | The transcript can be edited before it is sent. | `docs/product-scope.md` (F18) | verified (docs) |
| M3 | Camera: the system camera app writes one photo to `cache/camera/` through the FileProvider. It is attached only when the user sends. | `session/CameraCapture.kt`; `res/xml/camera_paths.xml` | verified (file path). Attach-on-send: verified (docs). |
| M4 | Image attachments go to the model only when the chosen model accepts images. The composer blocks images otherwise ("This model cannot read images"). | `core/crates/tether-providers/src/image.rs` (`supports_images == No` check); `core/crates/tether-ffi/src/sessions.rs` (`model_supports_images`); `res/values/strings_composer_ext.xml` (`composer_image_unsupported`) | verified |
| M5 | Share sheet: text or files shared from other apps open a project picker, then start a session with that content. | main manifest (`SEND`, `SEND_MULTIPLE` filters); `share/ShareInbox.kt`; `share/CoreShareFileStore.kt` | verified (picker: verified (docs)) |
| M6 | Gallery and file pickers use `GetContent` or `OpenDocument`, and the user picks the file. These pickers are in the artifact and data screens, not in the composer. | `artifacts/DesignImage.kt`; `artifacts/DataImport.kt` (in `app/tether`) | verified |
| M7 | The composer has no gallery picker. Image attachments come from the camera app (M3). Shared images arrive through the share sheet (M5). | grep of `session/` for `GetContent`, `PickVisualMedia`: no match | verified |

## 1.10 Security and privacy controls in the app

| # | Fact | Evidence | Status |
|---|---|---|---|
| X1 | Optional app lock with biometric. | `settings/AppLock.kt`; `settings/PrivacyScreen.kt` (`setAppLock`) | verified |
| X2 | Saved keys are shown only after a biometric check. The window is marked `FLAG_SECURE` while a key is revealed. The onboarding screen does not set `FLAG_SECURE`. | `providers/ProviderDetailScreen.kt` (`authenticateForKeyReveal`; `addFlags(FLAG_SECURE)`) | corrected |
| X3 | The Keystore key does not require biometric to unwrap (`setUserAuthenticationRequired(false)`). The biometric check guards the reveal UI, not the decryption. | `android/core-bridge/src/main/kotlin/app/tether/core/KeystoreSecretsPlatform.kt` | verified |
| X4 | Preview web view: file access and content access are off, and only a local preview origin loads. Web storage is cleared. | `preview/PreviewWebView.kt` (`allowFileAccess = false`, `allowContentAccess = false`, `WebStorage.deleteAllData()`) | verified |
| X5 | Path guard in the core: it canonicalizes paths and blocks `..` escape and symlinks out of the workspace root. | `docs/architecture.md` (section 10). Code not traced today. | verified (docs) |
| X6 | New. Optional screen capture protection: Settings > Privacy, "Hide Tether in screenshots and recent apps". Default off. It sets `FLAG_SECURE` live. | `settings/PrivacyScreen.kt`; `settings/SettingsStore.kt` (`HIDE_IN_SCREENSHOTS`, default `false`); `MainActivity.applyScreenCaptureProtection`; `settings/PrivacyProtection.kt` (`shouldUseSecureWindow`) | verified |
| X7 | New. Bypass mode asks for a biometric check before a session switches to it. | `session/SessionSheetHost.kt` (`authenticate` calls `authenticateForKeyReveal(bypassTitle, ...)`) | verified |
| X8 | New. Project network access is a three-state choice: ask, allow, or deny. A command that needs the network in a project with no choice asks once, always for the project, or denies. | `docs/architecture.md`; core approval code not traced today | verified (docs) |

## 1.11 Children

No child-directed feature, age gate, or child-specific content was found. The product is for developers (`docs/project-overview.md`). Whether to declare a target age group is a decision for Blair (see `README.md`). Model provider and GitHub terms set their own age rules. This file does not state them.
