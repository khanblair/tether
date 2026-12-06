# Google Play store documents

These files prepare the Tether listing on Google Play. They are drafts for Blair. Nothing here is submitted, published, or posted. The code facts were checked on 2026-12-03 on branch `feat/close-gaps`.

## Files

| File | What it is | Status |
|---|---|---|
| [facts.md](facts.md) | The facts the listing, policy, and forms depend on. Each row names the file and symbol. | Checked against the code today. Some rows are unverified (see the status column). |
| [listing.md](listing.md) | Draft Play listing: short and full description, and notes. | Draft. Blair decides the wording. |
| [privacy-policy.md](privacy-policy.md) | Pointer to the published policy in `docs/legal/privacy-policy.md`. | The policy is live on the site at `/privacy/`. |
| [google-console.md](google-console.md) | The Google Cloud console values, what GitHub Pages covers, and the custom domain steps. | Checked 2026-12-06. Blair enters the values. |
| [data-safety.md](data-safety.md) | Draft answers for the Play Data safety form. | Draft. Blair decides the Play classification. |

## Status

- Code facts: checked for the Play build (`play` flavor) and the full build (`full` flavor). The Play build is the one for the store.
- Corrected since the first draft: the battery permission is gone, the in-app backup has a UI, logs are written and can be exported, the Play build makes no update request, TLS is not one stack (see `facts.md`), and images and web search reach the provider.
- Not done, and not in the code: device checks, performance numbers on the reference device, TalkBack and 200 percent font runs, the Play listing and review, app signing, the trademark check (decision D11 and open question Q6), and the runtime pack pins (`tools/packs` has unpinned values).
- Screenshots, icon, and feature graphic: not started. Blair checks the UI in the emulator.

## Decisions only Blair can make

Each item says what the code does today. Blair chooses the wording or the behavior.

1. **Play classification of model provider transfers.** Messages, photos, files, and web search go to the provider the user chose. Play may count this as "shared". Choose the Data safety answers for each row. See `data-safety.md`.
2. **Update check in the Play build (closed by code, confirm it).** The `play` flavor makes no update request now (F14). The earlier draft asked whether to keep the check and state it, or gate it off. The code already gates it off. Confirm this is the behavior you want for the listing.
3. **Play policy for an agent that runs commands.** The Play build runs shell commands in the Wasm sandbox, runs git (including push), and has MCP and skills. Linux mode is off there (F4). Check Play's Device and Network Abuse and Malicious Behavior rules before submission. The app declares `FOREGROUND_SERVICE_SPECIAL_USE` with two subtypes (P7). Check whether the Play Console needs a foreground service declaration for these.
4. **Stdio MCP servers in the Play build.** A stdio MCP server runs a command on the phone, after the user confirms it (N15). The full build runs these through the PRoot builder. The Play build has no PRoot (F5). Decide whether stdio servers stay in the Play build, and whether the listing and policy mention them.
5. **Speech recognizer audio path.** Tether sends no audio itself (M1). Whether the phone's recognizer sends audio to a cloud service depends on the phone maker or Google. Choose: answer "No" for audio and say so in the policy, or disclose it as shared with a system service. The policy draft does the second.
6. **In-app backup (now has a UI).** The backup has a passphrase option and an "Include chat history" switch (B6, B7). The file is saved where the user picks it. Confirm the policy's backup section (section 8), and confirm that the backup file is not uploaded anywhere.
7. **Log contents.** Logs are redacted for saved keys and the GitHub token (S11). Whether the log holds no file contents is unverified. Confirm after a trace, or tell me to word the policy more narrowly.
8. **Web fetch approval.** The agent's `web_fetch` asks for approval outside Bypass mode (N12). The approval rule is from the docs, not a code read. Confirm it, then confirm the "Web browsing" answer in the Data safety form.
9. **Keystore keys on uninstall.** Whether uninstalling removes the Keystore keys is unverified (D4). Either confirm on a device, or word the policy as "uninstall removes the app's private files, and Delete all app data removes saved keys". The policy draft has a placeholder.
10. **Runtime pack download.** Both flavors set the pack manifest URL to null (N16), so no pack is downloaded. The policy draft has no pack download. Confirm this is the plan until the pack pins are done.
11. **Target age group.** No child-directed feature was found (section 1.11). Choose the target audience, and whether to declare under 13 or 18 and over. The policy says the app is "not directed at children".
12. **Developer name, contact, and the policy URL.** The policy is live on the site at `/privacy/` (decision D80). It names Akandwanaho Blair, the owner in `docs/project-overview.md`, as developer. The contact is the GitHub issues page, because the repo holds no public email address. Confirm the name, and add an email address to `docs/legal/` if you want one. Play needs the policy URL in the listing. The Google consent screen needs a custom domain, see `google-console.md`.
13. **Wording about affiliation and trademarks.** The listing says Tether is not affiliated with the providers or GitHub, and names them. Confirm the wording and the trademark use of the provider names (see the open trademark check, D11 and Q6).
14. **Provider data retention.** Tether cannot control how long Anthropic, OpenAI, Google, DeepSeek, OpenRouter, or GitHub keep data. The policy points users to each service. Confirm this is enough, and whether to name each service's policy link.
15. **Repo visibility and license.** The listing does not say "open source". If the repo is public with a license, Blair may want a line about it. Unverified.
16. **"One developer" claim.** The listing says Tether is written by one developer. Confirm, or reword.
17. **Screen capture switch.** The switch "Hide Tether in screenshots and recent apps" is off by default (X6). The listing mentions it. Confirm the default.

## Resolved since the first draft

- Minimum SDK (F11) is API 29, and target SDK (F12) is API 36. Both are read from `android/build-logic`.
- `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` is removed from the manifests, so it is not in the permission list (P-table in `facts.md`).
- The published policy words items 5, 7, 8, and 9 narrowly, so none of them blocks it: voice audio is handled by the phone's recognizer, logs are redacted for saved keys and the GitHub token and are never uploaded, web fetch asks as the permission mode decides, and uninstall removes the app's private files. Check each against a device before the Play submission.

## After the decisions

Once Blair decides, `docs/progress-tracker.md` and any doc that describes the Play build need the matching update. That update is not part of these drafts. The progress tracker belongs to the main session.
