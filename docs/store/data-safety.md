# Google Play Data safety answers (draft)

> DRAFT for Blair. Not submitted. Play's definitions of "collected" and "shared" are Blair's call. Items marked "Blair to confirm" are in `README.md`. Facts cited here are in `facts.md`. Checked against the code on 2026-12-03, Play build (`play` flavor).

## How this draft reads the rules

- "Collected" here means the app or the core sends the data off the device, to a service the user chose. Tether has no server of its own, so the developer receives nothing.
- Data sent to the model provider the user chose, or to GitHub, is marked "Shared" with a third party at the user's direction. Blair to confirm how Play Console should classify this.
- A feature the user must start is marked "Optional". A feature that always runs is marked "Required".
- The full build (GitHub Releases) is not on Play. Its extra network calls, such as the update check, are not in these answers.

## Answers by data type

| Play data type | Collected | Shared | Optional or required | Purpose | Encrypted in transit | Deletion available | Reason and facts |
|---|---|---|---|---|---|---|---|
| Location (approximate and precise) | No | No | n/a | n/a | n/a | n/a | No location permission or code (P10). |
| Personal info (name, email, user IDs, address, phone, race, politics, religion, sexual orientation, other) | No | No | n/a | n/a | n/a | n/a | No account, no profile, no developer server (section 1.7). GitHub account data goes between the user and GitHub only. |
| Financial info (payment info, purchase history, credit score, other) | No | No | n/a | n/a | n/a | n/a | No payment code. Cost counters stay in the local database (S1). |
| Health and fitness | No | No | n/a | n/a | n/a | n/a | No health permission or data. |
| Messages (emails, SMS, in-app messages) | Yes. Prompts and chat text go to the provider the user chose. | Yes, at user direction (model provider; GitHub for pull request text) | Required for the chat feature the user starts | App functionality | Yes, HTTPS (N2 to N7) | Yes. Delete chat history, or Delete all app data (D1). The provider's retention is outside Tether (D5). | Chat text is sent to the chosen provider (N2 to N6). Blair to confirm the classification. |
| Photos and videos | Yes, only images the user attaches, and only when the chosen model accepts images | Yes, at user direction (model provider) | Optional. The user attaches the image (M3, M4). | App functionality | Yes, HTTPS | Yes. Clear the cache, or Delete all app data. The provider's retention is outside Tether. | Images go to the model only when it accepts them (M4). The composer has no gallery picker (M7). |
| Audio files | No (Tether does not record, store, or send audio) | No (Tether side). The system recognizer path is unverified. | Optional (voice input, user taps the microphone) | App functionality | n/a for Tether | Not applicable | Audio is handled by Android's speech recognizer (M1). Blair to decide (see `README.md`). |
| Files and docs | Yes. Project files the agent reads, and tool results. | Yes, at user direction (model provider). GitHub, when the user pushes (N9). | Required for the agent to work on a project | App functionality | Yes, HTTPS | Yes. Delete the project in the app, or Delete all app data. A copy in a folder the user chose stays until the user deletes it. | File content the agent reads goes to the chosen provider (N2 to N6). Pushes go to GitHub (N7, N9). |
| Calendar | No | No | n/a | n/a | n/a | n/a | No calendar permission or code (P10). |
| Contacts | No | No | n/a | n/a | n/a | n/a | No contacts permission or code (P10). |
| App activity (app interactions, in-app search history, installed apps, other user-generated content) | No (no developer collection). Session history stays on the phone. | No | n/a | n/a | n/a | Yes. Delete all app data. | No analytics (section 1.6). Prompts are covered by "Messages" and "Files and docs". |
| Web browsing | Yes, only the requests the user starts: (a) a web search query, sent to the provider the user chose, when the user turns web search on (N13); (b) a URL the agent fetches, after approval (N12). | Yes, at user direction (model provider, and the public site for a fetch) | Optional. Web search is a per-session switch. Web fetch needs approval, unless the user is in Bypass mode [Blair to confirm]. | App functionality | Yes, HTTPS | Yes. Delete chat history, or Delete all app data. | The fetched page text goes to the model as a tool result (N12). Blair to confirm this answer. |
| App info and performance (crash logs, diagnostics, other) | No | No | n/a | n/a | n/a | Yes. The next crash overwrites the local crash file. Delete all app data removes it and the logs. | The crash report and logs are written to local files only. No upload code (N1, S8, S11). |
| Device or other IDs (advertising ID, device ID, other) | No | No | n/a | n/a | n/a | n/a | No advertising ID, no `AD_ID` permission, no device ID sent (section 1.6). |

Notes on the table:
- A backup file (B7) is saved where the user chooses. Tether does not upload it. It is not a separate row.
- "Files and docs" and "Messages" are the rows that matter most. Blair decides how Play classifies provider transfers.

## Other Data safety answers

- **Data is encrypted in transit:** Yes. All app network calls use HTTPS. Cleartext is blocked except for the local preview server (B4, B5). Git over HTTPS uses a TLS verifier that checks the Android trust store (see the note in `facts.md` section 1.4).
- **Users can request data deletion:** Yes, in the app: "Delete all app data" (D1). The developer holds no user data to delete. Deletion at a model provider or at GitHub is up to that service (D5).
- **Data is sold to third parties:** No. No data goes to the developer, and nothing is sold. Blair to confirm the wording in the policy.
- **Independent security review:** unverified. Do not claim one.
- **Families policy:** not applicable. The app is not child-directed (section 1.11). Blair to decide the target audience (see `README.md`).

## What to check before submitting

1. Blair confirms the classification of the provider transfers (Messages, Photos, Files, Web browsing).
2. Blair confirms the answer for audio, after the speech recognizer path is known.
3. The Data safety answers match the policy in `docs/legal/privacy-policy.md`, and the policy URL is live.
4. Re-run the code checks in `facts.md` if the network code changes. The rows cite files and symbols so the check is quick.
