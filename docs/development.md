# Development

Status: draft 0.2, 18 Nov 2026.

Tether users need no PC. Building Tether itself does: development happens on macOS, Linux, or Windows with WSL2.

## 1. Required tools

| Tool | Version | Why |
|---|---|---|
| rustup and Rust stable | Pinned in `rust-toolchain.toml` | Core build |
| Android Rust targets | `aarch64-linux-android`, `x86_64-linux-android` (installed by the toolchain file) | Cross-compiling the core |
| cargo-ndk | 4.x (tested with 4.1.2) | Builds `.so` files per ABI |
| Android Studio | Latest stable | IDE, SDK manager, emulator, profiler. Optional: the command line works without it |
| JDK | 21 (17 or newer works; CI uses 21) | Runs Gradle. Code compiles to Java 17 bytecode |
| Android SDK | Platform 37 (`compileSdk`), build tools 36.0.0, platform tools | App build. AndroidX libraries in the version catalog need `compileSdk` 37 |
| Android NDK | 27.1.12297006, pinned in `android/gradle.properties` as `tether.ndkVersion` | Native build |
| just | 1.x | Command runner |
| Node.js | 22.18 or later (24 in CI) | Runs the TypeScript tooling directly: token generator, icon export, docs site |
| pnpm | 11 (`packageManager` in `package.json`) | Installs the Node tooling from `pnpm-lock.yaml` |
| cargo-deny | Latest | License and advisory checks |
| An emulator or a physical Android device | Android 10+. Apple silicon Macs run arm64 emulators; Intel machines and CI use x86_64 | Running the app. A physical device, ideally the reference device, is needed for background, battery, and Linux mode testing |

## 2. First-time setup

```
git clone https://github.com/khanblair/tether.git
cd tether
just setup          # checks tools, installs the pinned Rust toolchain, cargo-ndk, cargo-deny, and Node packages
just run            # build fullDebug, install it on the connected device or emulator, and start it
```

Tokens and bindings are committed, so a fresh clone builds without `just tokens` or `just bindings`. Run those two only after changing `tokens/tokens.json` or the Rust FFI surface.

`.env` is not needed until provider tests exist (P1). When it is, copy `.env.example` to `.env` and add keys (section 5).

`just setup` stops with a clear message if the NDK in `gradle.properties` is missing. Install it with `sdkmanager "ndk;27.1.12297006"` or from Android Studio's SDK Manager under SDK Tools, "NDK (Side by side)".

To run on an emulator: start one (`emulator -avd <name>`), then `just run`. P0 was verified on a Pixel 9 arm64 emulator.

To run from Android Studio, open `android/`, pick the `fullDebug` build variant, and press Run. A debug APK holds the core for both ABIs and is about 360 MB, which can fill a small emulator (`INSTALL_FAILED_INSUFFICIENT_STORAGE`). On an arm64 emulator, build one ABI: add `tether.abis=arm64-v8a` to `~/.gradle/gradle.properties` (not to the repo's `gradle.properties`). The debug APK drops to about 135 MB and the Rust build time halves. CI and releases never set it, so they build both ABIs.

## 3. Workspace layout

See project-structure.md. Day to day you will mostly touch `core/crates/tether-engine`, a provider or tool crate, and one `android/feature-*` module.

Open `android/` in Android Studio. Open the repo root in a Rust-aware editor (RustRover or VS Code with rust-analyzer) for the core. Gradle builds the core automatically through the `tether.rust-core` convention plugin (`CargoNdkTask`), so one Run in Android Studio builds both.

## 4. Dev mode

Status: planned (P1 and later). Debug builds will add a **Developer** section at the bottom of Settings:

| Option | What it does |
|---|---|
| Fake provider | Scripted model that replays a YAML script from `core/fixtures/scripts/`; no network, no cost |
| Event log | Live list of `CoreEvent`s with timestamps |
| Kill process during next tool | Tests process-death recovery |
| Network simulator | Adds latency, drops, or offline periods to core HTTP |
| Show recomposition counts | Overlay for Compose performance work |
| Reset onboarding | Shows first-run screens again |
| Open data folder | Shares a zip of `files/` minus `secrets/` for debugging |

## 5. Environment variables

Stored in `.env` at the repo root, read by `just` recipes and test runners. Never committed.

| Variable | Used by | Purpose |
|---|---|---|
| `TETHER_TEST_ANTHROPIC_KEY` | Live smoke tests | Anthropic key for cheap-model tests |
| `TETHER_TEST_OPENAI_KEY` | Live smoke tests | OpenAI key |
| `TETHER_TEST_GEMINI_KEY` | Live smoke tests | Gemini key |
| `TETHER_TEST_DEEPSEEK_KEY` | Live smoke tests | DeepSeek key |
| `TETHER_TEST_OPENROUTER_KEY` | Live smoke tests | OpenRouter key |
| `TETHER_TEST_GITHUB_TOKEN` | GitHub tests | Fine-grained token for the test repo |
| `TETHER_TEST_REPO` | GitHub and CI tests | `owner/name` of a dedicated test repo |
| `TETHER_GOOGLE_CLIENT_ID`, `TETHER_GOOGLE_CLIENT_SECRET` | Build | Client id and secret of the Google OAuth client of type "TVs and Limited Input devices" for the Google Workspace sign-in. A local build can use the Gradle properties `tether.google.clientId` and `tether.google.clientSecret` instead. Read by `android/app/build.gradle.kts` into the `google_oauth_client_id` and `google_oauth_client_secret` strings. The secret of this client type is not confidential, but it is never committed; the release workflow takes it from the repository secret of the same name. With no value the app says Google is not available in this build. See "Google sign-in" below. |
| `TETHER_GITHUB_CLIENT_ID` | Build | OAuth app client ID for Sign in with GitHub (the device flow). Public, not a secret. Read by `android/app/build.gradle.kts` into the `github_oauth_client_id` string. The release workflow takes it from the repository variable of the same name. With no value the app says sign-in with GitHub is not set up and offers a token. See "GitHub sign-in" below. |
| `TETHER_KEYSTORE_PATH` | Release builds | Path to the release keystore |
| `TETHER_KEYSTORE_PASSWORD` | Release builds | Keystore password |
| `TETHER_KEY_ALIAS` | Release builds | Signing key alias |
| `TETHER_KEY_PASSWORD` | Release builds | Signing key password |
| `TETHER_MANIFEST_KEY` | Pack and rootfs releases | Ed25519 private key for signing manifests |

In CI these come from GitHub Actions secrets. The release workflow reads the keystore as a base64 string, so its secret has a different name from the local variable:

| Secret | Local equivalent |
|---|---|
| `TETHER_KEYSTORE_BASE64` | The file at `TETHER_KEYSTORE_PATH`, encoded with `base64` |
| `TETHER_KEYSTORE_PASSWORD`, `TETHER_KEY_ALIAS`, `TETHER_KEY_PASSWORD` | Same names |
| `PLAY_SERVICE_ACCOUNT_JSON` | The Google Play service account key (JSON) for the internal track upload. Optional: without it the release workflow skips the upload and still publishes the GitHub Release (D69). Create it in the Play Console under API access, give it release access to the app, and add the JSON as this repository secret |

Only the four signing variables are used today. The provider and GitHub test variables are used from P1 and P4.

## 6. Real services in development

- Use the fake provider for UI work and engine tests. Use real providers only for adapter work and smoke tests.
- Smoke tests use the cheapest model of each provider and cap output at 64 tokens.
- GitHub work uses the dedicated test repo in `TETHER_TEST_REPO`, never a personal or production repo.
- Linux mode needs a real download of the Alpine root filesystem; use Wi-Fi.
- Keep a monthly spend limit on every test key at the provider's dashboard.

### Sample skills

The sample skills live in `core/crates/tether-skills/samples/`, one folder per skill, with `NOTICE.md` and the license texts in `licenses/`. Each is an unmodified copy of a skill from a public repository (the Codex-only `agents/` folder and repository READMEs are left out). `src/samples.rs` embeds every file with `include_str!` in a table, and a test checks that each embedded file equals the file on disk, that each `SKILL.md` passes `parse_skill`, and that the scanner does not block it. To add a sample: copy the folder, add its files to the table, add a row to `NOTICE.md` with its source, license, and copyright (and the license text to `licenses/` when it is a new one), then run `cargo test -p tether-skills`. Only add skills whose license allows redistribution.

## 7. Everyday commands

| Command | What it does |
|---|---|
| `just setup` | Check tools; install the pinned toolchain, cargo-ndk, cargo-deny, and Node packages |
| `just run` | Build and install `fullDebug` on the connected device or emulator, then start it |
| `just run-play` | Same for `playDebug` |
| `just core` | `cargo build` for host |
| `just test` | All Rust, Kotlin, and tooling unit tests |
| `just test-core` | `cargo test --workspace` |
| `just test-android` | Gradle unit tests for all modules |
| `just test-tools` | `slop-lint` tests |
| `just test-device` | Instrumented tests on the connected device or emulator |
| `just smoke` | Live provider smoke tests (planned, P1) |
| `just lint` | rustfmt, clippy, ktlint, detekt, Android lint, token check |
| `just slop` | `tools/slop-lint` over docs, README, and every `strings*.xml` |
| `just smell-fixtures` | Prove Clippy and detekt fail on a function over the 50 line limit |
| `just commits` | Fail if a commit on this branch touches more than 15 files (compares with `origin/main`) |
| `just smells` | File length script and its self test. Complexity and length thresholds run inside `just lint` through Clippy and detekt |
| `just bindings` | Regenerate UniFFI Kotlin bindings |
| `just tokens` | Regenerate `Tokens.kt` and the Android color resources from `tokens/tokens.json`; fails if a contrast pair is too low |
| `just icons` | Render PNG brand assets from `images/logo.svg` |
| `just prototype` | Serve the mobile UI prototype at http://127.0.0.1:4173/ |
| `just site` | Build the website (landing page, legal pages, docs) into `site-dist/` |
| `just bench` | Core benchmarks (planned) |
| `just packs` | Build sandbox runtime packs locally (planned, P5) |
| `just proot` | Build the pinned full-flavor PRoot libraries for arm64 and copy them into `jniLibs` |
| `just linux-key` | Create the Linux manifest signing key outside the repository and print its public key |
| `just linux-manifest` | Download the pinned Alpine rootfs, verify its checksum, and prepare signed release files in `dist/linux/` |
| `just check` | `check-steps` (`lint`, `slop`, `smells`, `smell-fixtures`, `test`, and a bindings diff check), then `clean-build`: run before every push. Set `KEEP_BUILD=1` to keep the build output |
| `just clean-build` | Deletes the cargo targets and the Gradle build folders. The next build starts from nothing. Shared caches in your home folder stay |
| `just release-signing` | One time: create the release keystore and store it as the four GitHub secrets (run it in your own terminal) |
| `just release` | Build `assembleFullRelease` and `bundlePlayRelease` (needs the signing variables) |

### PRoot

`just proot` needs the pinned Android NDK and network access. It verifies the
PRoot commit and the talloc archive before building. The output is arm64-only.
Do not run it for the Play flavor.

### Publishing Linux mode

Run `just linux-key` on the publishing machine once. It creates the private Ed25519 key at `~/.tether-release/linux-manifest.key`, refuses to overwrite it, and prints the public key and path. Keep the private key outside the repository and never put it in logs, commits, or release files.

Run `just linux-manifest` to download the Alpine archive and its published `.sha256` file, verify the archive, and write `dist/linux/manifest.json`, `manifest.json.sig`, the archive, and its checksum. The recipe signs the exact bytes written to `manifest.json`; it does not upload files.

Create the GitHub release tagged `rootfs-<alpine version>` with `gh release create rootfs-<alpine version> --latest=false` and upload the four files from `dist/linux/`. Always pass `--latest=false`: the app updater reads `releases/latest`, and a rootfs release must never become it (the release script ignores tags that are not `vX.Y.Z`). Set `linux_rootfs_manifest_url` in `android/app/src/full/res/values/linux.xml` to `https://github.com/khanblair/tether/releases/download/rootfs-<alpine version>/manifest.json`, and set `linux_rootfs_key_hex` to the public key printed by `just linux-key` or `just linux-manifest`. The app stays unavailable until this release exists and an app build carries those values. Release `rootfs-3.22.2` was published on 2026-11-27 and `linux.xml` carries its manifest URL and public key (`cef8530843b6b56ab074e6333f7f6dfb0b87b40d146d69881dd5d2795aacd054`). The private key lives only in `~/.tether-release/linux-manifest.key` on the publishing Mac: back it up. A lost key means a new key, a new signed manifest, and a new app release.

The app downloads the manifest, its signature, and the root filesystem with its own HTTPS client. A GitHub release asset answers with a redirect to a CDN, so the client follows up to 5 redirects, only over HTTPS and only to `github.com` and `githubusercontent.com` hosts, and counts only a 2xx answer as a download. Before this was fixed on 28 Nov 2026 redirects were off, so Install fetched an empty manifest, failed its signature check, and the screen wrongly said the build was missing its settings. A download that fails its signature check says "The download failed its check." Any other failed setup shows the core's short reason on the Linux card, with a Repair button. The reason names the step and what went wrong, such as `manifest: HTTP 503`, `signature: timed out`, `connection lost while downloading`, or the end of the package installer's output after `base packages failed:`. It never holds a token or file contents. The client also sends no `Referer` header when it follows a redirect.

Two more things the first real Install on an emulator showed. The Alpine archive starts with a `./` root directory entry, which the extractor now skips (only a directory made of `.` components; every other path rule is unchanged). And installing the base packages rewrites some of the 87 files indexed from the archive (the musl libc, the package database, the certificate bundle, `etc/shells`), so when `apk add` finishes the setup stops tracking the files that changed. Without that, the integrity check reported "needs repair", the card went back to "Not set up", and Repair would have restored the old libc over the installed packages. A file the package manager did not change that goes missing is still reported and repaired. The package step may take up to 15 minutes. A phone that already has Linux mode installed gets new base packages, such as `curl`, when setup runs again. No migration is needed.

A server that the agent starts in Linux mode must be reachable at `127.0.0.1`, because the Preview and the server bar load that address. Alpine's own `/etc/hosts` also maps `localhost` to `::1`, so Vite (Node) listened on IPv6 loopback only and the Preview showed `net::ERR_CONNECTION_REFUSED` while the server was running. Every PRoot command now binds a private `etc/hosts` file from the Linux storage folder over `/etc/hosts`. It lists `127.0.0.1` only, and the command builder writes it when it is missing or different, so phones that already installed Linux mode get it without a reinstall. The rootfs's own `etc/hosts` is not touched, so the integrity index stays valid.

## 8. Testing notes

- Engine tests use the fake provider. Write a script in `core/fixtures/scripts/` for each scenario.
- Record new provider streams with `just record-stream <provider> <case>`; it saves SSE bytes with keys stripped. (Planned, P1.)
- Compose screenshot tests use Roborazzi. Update goldens with `just screenshots-record` only when the change is intended, and say so in the PR. CI runs `verifyRoborazziDebug` for `designsystem` and fails when an image differs.
- Background behavior cannot be tested on the emulator reliably. Use a physical device and the protocol below.

### Battery test protocol

1. Charge the reference device to 100%, then unplug.
2. Set brightness to 50%, Wi-Fi on, mobile data off.
3. Start a scripted 60-minute session with the fake provider set to real-world latency (2 to 8 s per response) and a sandbox run every 3 minutes.
4. Turn the screen off.
5. After 60 minutes, record battery percent. Target: under 8% used.

### Performance budgets

The budgets live in [architecture.md section 11](architecture.md#11-performance-budgets). `tools/bench-budgets.sh` runs the host benchmarks in `tether-store`, `tether-workspace`, and `tether-sandbox` (30 iterations each) and prints one table. It exits 1 when any budget fails. Run it on a quiet machine, with nothing else building.

Host results, 2026-12-05, Apple silicon laptop, 40 iterations. These guard against regressions. They do not replace the reference device.

| Budget | p50 | p95 | Limit |
|---|---|---|---|
| Store open and first query | 0.71 ms | 0.78 ms | 20 ms |
| Transcript load | 1.82 ms | 1.85 ms | 20 ms |
| FTS search over 10,000 messages | 14.31 ms | 14.62 ms | 20 ms |
| File index of 10,000 files | 38.71 ms | 42.91 ms | 500 ms |
| Grep over 10,000 files | 171.78 ms | 211.90 ms | 500 ms |
| Sandbox cold start | 15.86 ms | 22.84 ms | 100 ms |
| Sandbox cached start | 15.77 ms | 16.90 ms | 20 ms |

Grep searches on up to 4 threads for an index of 256 files or more (before that change the same run took p50 405 ms and p95 479 ms on this laptop). A p95 over 10 samples is the largest sample, so one noisy run can fail a budget. Use 30 or more iterations before you call a budget failed.

These budgets need the reference device and have no host benchmark: cold start to first frame (800 ms), no FFI call on the main thread, event delivery to the UI (16 ms at p95), text streaming rate (30 updates per second), transcript scroll and frame time, and total app memory (300 MB). Run each on the reference device, write the number in `docs/progress-tracker.md` under device and live checks, and keep the command or the steps next to it.

Database growth per session (P12-19, #261): a fixture with 40 messages and mixed tool results measures 503,808 bytes with large results offloaded to the blob store and 5,419,008 bytes inline, a saving of 90.70 percent. The test is `database_growth_measurement_prints_offloaded_and_inline_sizes` in `tether-engine`.

## 9. Production builds

```
just release        # builds signed fullRelease APK and playRelease bundle
```

Outputs:
- `android/app/build/outputs/apk/full/release/` one APK. It is universal (arm64-v8a and x86_64) unless you add `-Ptether.abis=arm64-v8a`, which builds the arm64-only APK. The release workflow builds both and publishes `tether-full-<tag>.apk` (arm64 only) and `tether-full-universal-<tag>.apk` (D51). The updater picks one by device ABI
- `android/app/build/outputs/bundle/playRelease/` an Android App Bundle for Play

Release builds enable R8 and resource shrinking. JNA and UniFFI classes are kept by `core-bridge/consumer-rules.pro` and `app/proguard-rules.pro`. Without signing variables the release build is unsigned, so `just release` is only useful with them set.

### App size

Sizes of `v0.0.17`, measured on an unsigned release build that matched the published file:

| Artifact | Size |
|---|---|
| `full` APK, both ABIs | 32.8 MB |
| `play` bundle | 60.4 MB |

Inside the `full` APK, the two copies of `libtether_core.so` are 26.7 MB (81%): x86_64 14.0 MB and arm64 12.7 MB. The dex is 4.7 MB, resources 1.1 MB (the five fonts are 0.9 MB raw of that), PRoot 0.3 MB. On disk each core copy is about 48 to 52 MB, and an arm64 phone holds the APK plus the extracted arm64 libraries, about 81 MB, because `useLegacyPackaging = true` is needed to run PRoot from `nativeLibraryDir`.

Tools and rules:
- `just apk-size <file>` prints a table of an APK or AAB by part. `tools/apk-size.sh <file> --name <key> --baseline tools/apk-size-baseline.json` also fails when the file grew more than 10% over the recorded baseline.
- `release.yml` runs that check for `full-arm64`, `full-universal`, and `play-aab`, writes the tables to the job summary, and fails the release on growth. After a size change you chose, run `just apk-size-baseline <arm64 apk> <universal apk> <aab>` and commit the new baseline.
- The size script has a self test (`tools/apk-size.sh --self-test`) that CI runs.

Native library packaging (P12-05): `useLegacyPackaging = true` applies to both flavors, because AGP 9.5.1 has no per-variant switch (the variant `JniLibsPackaging` has only `excludes`, `pickFirsts`, and `keepDebugSymbols`). `play` has no PRoot and does not need extraction. `-Ptether.legacyJniPackaging=false` turns it off for one Gradle run: the libraries then stay uncompressed in the bundle and are mapped in place, so an arm64 phone holds the core once (48.2 MB) instead of the compressed copy (12.7 MB) plus the extracted one, about 12.7 MB less on disk. The core is already 16 KB aligned (the `LOAD` segments are `0x4000` with the pinned NDK 27.1 and cargo-ndk 4.1.2). The release workflow does not use the property yet. Adopting it needs a device check that a Play build loads the libraries from the bundle. Never use it for `full`.

Profile of the arm64 core (48.2 MB, release profile `opt-level = "s"`, thin LTO, one codegen unit, stripped, `panic = "unwind"`). Read with `llvm-readelf` and `llvm-size` from the NDK:
- Sections: `.rodata` 22.28 MB (46.2%), `.text` 18.03 MB (37.4%), `.eh_frame` 3.03 MB, `.rela.dyn` 1.58 MB, `.gcc_except_table` 1.44 MB, `.data.rel.ro` 1.16 MB, `.eh_frame_hdr` 0.48 MB. The unwind tables are 4.95 MB (10.3%) and stay, because UniFFI turns panics into errors and needs unwinding.
- The 20 tree-sitter grammars are 22.8 MB of text and rodata before linking. The largest are Swift 3.97 MB, Kotlin 3.27 MB, C++ 3.26 MB, TypeScript and TSX 2.71 MB, Ruby 2.00 MB, PHP 1.94 MB, Bash 1.30 MB, and Rust 1.05 MB.
- Result of P12-07 (measured on a local unsigned arm64 release build): with the five optional grammars off, the core library is 38.5 MB (12.3 MB inside the APK), 9.7 MB less than 48.2 MB, and the whole `full` arm64 APK is 18.04 MB (18,913,626 bytes), under the 19 MB target of P12-03.
- The wasmtime and cranelift family (27 crates), `gix` (54 crates), and the network crates are the largest Rust crates by `.rlib` size (276 MB, 74 MB, and 59 MB of rlibs). Those are pre-link sizes, so they rank suspects and are not shares of the final library.
- Not measured: dex compile output on a phone, the Play per-device download, and the Linux image and package sizes. `cargo bloat` is not installed here, so exact per-crate shares of the final library are open.

## 10. Targets

| Setting | Value |
|---|---|
| `minSdk` | 29 (Android 10) |
| `compileSdk` | 37 |
| `targetSdk` | 36 now. Raise it to the level Google Play requires at release time; check before each release |
| ABIs | `arm64-v8a` (devices and Apple silicon emulators), `x86_64` (Intel emulators, CI, and a few devices) |
| Application IDs | `io.github.khanblair.tether` (play) and `io.github.khanblair.tether.full` (full), so both can be installed side by side |
| Kotlin packages | `app.tether.*`. The package name is separate from the application ID |

## 11. Signing

- `play`: upload key in the release keystore; Google Play App Signing holds the app signing key.
- `full`: signed with the release keystore directly. Users update from GitHub Releases; the signature never changes.
- Run `just release-signing` once, in your own terminal (it needs a terminal for the password prompt). It creates the keystore at `~/.tether-release/tether-release.keystore` (outside the repo) and stores it, with its password, as the four repository secrets `TETHER_KEYSTORE_BASE64`, `TETHER_KEYSTORE_PASSWORD`, `TETHER_KEY_ALIAS`, and `TETHER_KEY_PASSWORD`, plus the certificate fingerprint as the repository variable `TETHER_CERT_SHA256`. The password is typed at the prompt and never printed.
- The script never overwrites a keystore and refuses to replace secrets that already exist. If it stops after creating the keystore, run `just release-signing --existing` to store it. `--replace` allows replacing secrets, which locks `full` users out of updates once a release has shipped.
- `release.yml` pins the fingerprint: it fails when an APK is signed with any other key. It also fails with a clear message while any secret or the variable is missing.
- Back up the keystore and passwords in two separate offline places. Losing it means `full` users cannot update.
- Runtime pack manifests use `TETHER_MANIFEST_KEY`. Linux rootfs publishing uses `~/.tether-release/linux-manifest.key`; the matching public key is compiled into the full app, so rotating it needs an app release first.

## 12. Versions

- Semantic versioning: `MAJOR.MINOR.PATCH`.
- The version lives in one place: `version` under `[workspace.package]` in `core/Cargo.toml`. Gradle reads it for `versionName` and `versionCode`, and the core reports it through `version()`, so the app and the core cannot differ. The instrumented test `NativeLibraryTest` checks this on a device.
- `versionCode = MAJOR * 1_000_000 + MINOR * 10_000 + PATCH * 100 + ABI`, where ABI is 0 for the universal APK and bundles. The 1 and 2 values for `arm64-v8a` and `x86_64` apply once split APKs ship (P10).
- Database migrations are numbered and never edited after release.

## 13. Release steps

1. Confirm every P10 task for the release is done in progress-tracker.md.
2. Update `CHANGELOG.md` from merged PR titles; run `just slop CHANGELOG.md` on it.
3. Releases are automatic (D34): every merge to `main` that changes code publishes the next patch version. To publish a specific version instead (a minor or major, or a version you pick), run `just bump minor` (or `major`, or an exact `X.Y.Z`); it edits `core/Cargo.toml` and `core/Cargo.lock`, refuses a version that already has a tag, and merging that change publishes exactly that version. Gradle and the core both read the version.
4. Run `just check` and `just test-device` on the reference device.
5. Merge the pull request into `main`. There is no manual tag and no draft.
6. `release.yml` runs on every push to `main` except a push that only changes docs, Markdown, the prototype, or `.github/`. `tools/release-version.sh` picks the version: a version in `core/Cargo.toml` with no tag yet is published as it is; otherwise the next patch after the newest tag (a part stops at 99, then carries, because `versionCode` keeps two digits per part). The workflow sets that version in the build, builds both flavors, signs them with the keystore secrets, checks the signature against the pinned fingerprint, writes `SHA256SUMS`, and publishes the GitHub Release with the `full` APK and the `play` bundle, with notes from the merged pull requests. It then tries to push a `chore: release vX.Y.Z [skip release]` commit that sets the version in `core/Cargo.toml`; if that push is refused, the next run works from the tags. A failed release leaves no tag, so the next push tries again. Put `[skip release]` in a pull request title to skip one merge, or set the repository variable `AUTO_RELEASE` to `false` to stop automatic releases (the manual run in the Actions tab still works). Every release reaches all `full` users at once, with no staged rollout (D22).
7. Download the `full` APK from the release, install it on a clean device, and run the release smoke checklist (onboarding, one session per provider, sandbox run, CI run, Linux mode setup, rewind).
8. If the smoke test fails, fix it and merge: the next merge publishes the next patch. Delete the bad release only after that, and only if nobody installed it: `gh release delete vX.Y.Z --cleanup-tag`.
9. Upload the `play` bundle to the internal track, then closed testing, then production with staged rollout at 10%, 50%, 100% over a week.
10. Record the release in progress-tracker.md.

## 14. Troubleshooting

| Problem | Likely cause | Fix |
|---|---|---|
| `UnsatisfiedLinkError: libtether_core.so` | Core not built for the device's ABI | `just run` again; check the device ABI with `adb shell getprop ro.product.cpu.abi` |
| `cargo ndk` fails with "no such command" | cargo-ndk is not installed | `cargo install cargo-ndk --locked`, or `just setup` |
| Gradle fails "requires libraries and applications that depend on it to compile against version 37" | `compileSdk` is below what AndroidX needs | Install `platforms;android-37.0` with `sdkmanager` |
| Gradle wrapper download times out | Slow network to `services.gradle.org` | Run again; the wrapper timeout is 60 s with 3 retries |
| `NoClassDefFoundError` for JNA in release | R8 removed JNA classes | Check `proguard-rules.pro` keep rules |
| Bindings job fails in CI | Generated Kotlin out of date | `just bindings` and commit |
| `cargo ndk` cannot find the NDK | `ANDROID_NDK_HOME` unset or wrong version | Install the pinned NDK; `just setup` prints the expected path |
| Sandbox runs fail after an app update | Precompiled modules from an older Wasmtime | The cache key includes the engine hash; clear `files/runtimes/*/cwasm` from the Developer menu if it persists |
| Linux mode setup fails on the emulator | Emulator image lacks the needed syscalls or ptrace behavior | Test Linux mode on physical devices |
| Long runs stop on Samsung or Xiaomi | Battery optimization | Follow the in-app guidance; check "Never sleeping apps" on Samsung |
| Live smoke test returns 429 | Provider rate limit | Wait, or lower concurrency with `TETHER_SMOKE_SERIAL=1` |
| Approval notification does nothing when tapped | Notification permission denied on Android 13+ | Grant notifications in system settings |

## Website

`just site` (or `node tools/site/build.ts`) builds the website into `site-dist/`. `pages.yml` deploys it to GitHub Pages on every push to `main` that touches `docs/`, `images/`, `tokens/`, `tools/site/`, or the workflow, and again when a Release run succeeds. The build asks GitHub for the newest release (`tools/site/release.ts`) so the download page links straight to the APK files; when the lookup fails, the page links to the Releases page instead. `node --test tools/site/release.test.ts` tests the lookup (`just test-tools` runs it).

- Pages: the landing page, download, security, connectors, the Google Workspace page, the privacy policy and terms, every `docs/*.md` file, and a 404 page. Each page is a module in `tools/site/pages/`.
- Legal text: `docs/legal/privacy-policy.md` and `docs/legal/terms.md` become `/privacy/` and `/terms/`. Change the policy there, in the same pull request as the behavior it describes, and keep it in line with `docs/store/facts.md`.
- Screenshots on the landing page are `images/site/app-home.jpg` and `images/site/app-sessions.jpg`. Replace them when the app screens change.
- Checks: the build fails on a broken link or heading, a page with no title or description, an image with no alt text or size, placeholder text in a page that is not a doc, or a missing Limited Use statement on the privacy and Google pages.
- Custom domain: set the repository variables `SITE_URL` and `SITE_DOMAIN`. The steps, and why the Google consent screen needs a custom domain, are in `docs/store/google-console.md`.

## Google sign-in (device flow)

The Google screen under Settings, Connectors signs in with Google's device flow (`docs/specs/google-workspace.md`). It needs an OAuth client of type "TVs and Limited Input devices" in a Google Cloud project.

1. In Google Cloud Console create a project, enable the Drive API and the Sheets API, and set up the OAuth consent screen with the scopes `drive.file`, `openid`, and `email`.
2. Create an OAuth client of type "TVs and Limited Input devices" and copy its client id and secret.
3. For release builds, store the id as the repository variable and the secret as the repository secret: `gh variable set TETHER_GOOGLE_CLIENT_ID --body "<client id>"` and `gh secret set TETHER_GOOGLE_CLIENT_SECRET`.
4. For a local build, pass `-Ptether.google.clientId=<id> -Ptether.google.clientSecret=<secret>` to Gradle, or export the two environment variables.

While the consent screen is in Testing, Google ends refresh tokens after 7 days and allows 100 test users. Publishing needs only a short review because `drive.file` is not a sensitive scope. The home page, privacy policy, and terms addresses for the consent screen come from the website, and publishing needs a custom domain: see `docs/store/google-console.md`.

## GitHub sign-in with a code (device flow)

The app can sign in to GitHub by showing a one-time code. It needs the client ID of a GitHub OAuth app. The ID is public. No client secret is used.

1. On github.com open Settings, Developer settings, OAuth Apps, New OAuth App. Use the name Tether, the homepage `https://github.com/khanblair/tether`, and any callback URL (the device flow does not use it).
2. Open the app's page and tick Enable Device Flow, then save.
3. Copy the client ID (it looks like `Iv1.` or `Ov23` followed by letters and digits).
4. For release builds, store it as the repository variable: `gh variable set TETHER_GITHUB_CLIENT_ID --body "<client id>"`.
5. For a local build, export `TETHER_GITHUB_CLIENT_ID` before running Gradle.

The sign-in asks GitHub for the scopes `repo workflow gist read:org read:user user:email notifications`, so the agent's `github_api` tool can work with repositories, Actions, gists, organizations, and notifications. It does not ask for `delete_repo` or any admin scope. A pasted token keeps whatever scopes it has.
