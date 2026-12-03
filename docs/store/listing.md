# Google Play listing (draft)

> DRAFT for Blair. Not for submission. Every claim here must match the code in `facts.md`. Items in square brackets need a decision or a value from Blair. Read `README.md` for the open decisions.

Checked against the code on 2026-12-03. Facts cited as F, P, N, S, M, X, and D numbers are in `facts.md`.

## Listing fields

- App name: Tether
- Application ID: `io.github.khanblair.tether` (Play build, F1)
- Short description (80 characters or fewer, 61 characters now):

  > Coding agent for your Android phone. Use your own AI API key.

- Full description (about 2,000 characters, under the 4,000 limit):

  > Tether is a coding agent for your phone. Describe a task. The agent reads your project, edits files, and runs commands. It shows each change for you to approve before it is kept.
  >
  > Bring your own key. Tether works with API keys from Anthropic, OpenAI, Google Gemini, DeepSeek, and OpenRouter. Tether has no account and no server of its own. Your keys are stored on the phone, encrypted with a key in the Android Keystore.
  >
  > What it does
  > - Chat with a model inside a project. Each session keeps its own history, token count, and cost.
  > - Read, search, create, edit, and move files in the project folder.
  > - Run commands in a sandbox on the phone. Each run shows its command before it starts.
  > - Choose a permission mode: Plan, Ask, Accept edits, Auto, or Bypass. Risky actions always ask first.
  > - Review each change as a diff, and rewind to an earlier checkpoint.
  > - Work with GitHub. Sign in with GitHub, or paste a personal access token. Clone a repository, commit, push, open a pull request, and read Actions runs.
  > - Add remote MCP servers that you enter yourself. Their addresses must use https.
  > - Install skills from a GitHub URL. Keep notes in a memory file and in a vault of Markdown notes on the phone.
  > - Speak your prompt with the Android speech recognizer. Attach a photo you take with the camera app, to models that accept images.
  > - Turn on web search for a session, if the model supports it.
  > - Track token use and cost per turn, session, and project. Set a budget that pauses the agent.
  > - Share text or files into Tether from other apps.
  > - Make a backup file, with an optional passphrase, and save it where you choose. Cloud backup is off.
  >
  > What leaves your phone
  > Your prompts, the project instructions, the files the agent reads, tool results, and any images you attach go to the model provider you chose. A web search query goes to that provider when you turn web search on. Your GitHub token and your repository requests go to GitHub. Web pages the agent fetches are requested from those sites. Tether itself sends nothing to any server of its own, because it has none.
  >
  > Privacy and control
  > - No ads, no analytics, and no crash report upload.
  > - Delete all app data from the Storage screen. It removes projects in the app, chat history, memory, vault notes, skills, settings, and saved keys.
  > - An app lock is optional. Saved keys are shown only after a biometric check.
  > - A setting hides the app in screenshots and recent apps. It is off by default.
  > - Cloud backup is off. A backup you make is saved where you choose.
  >
  > Requirements
  > You need an API key from one of the five providers. For GitHub work, you need a GitHub account. Some providers charge for usage. Tether shows the cost as it happens.
  >
  > Tether is written by [one developer, Blair to confirm]. It is not affiliated with Anthropic, OpenAI, Google, DeepSeek, OpenRouter, or GitHub. [Blair to confirm the trademark wording.]

## Notes for Blair

- The listing does not mention update checks. The Play build makes no update request (F14). The full build (GitHub Releases) does check for updates (N11). That build is not listed on Play.
- "Open source-style" is removed. The repo visibility and license are not confirmed (see `README.md`).
- "Risky actions always ask first" and "a budget that pauses the agent" come from the docs (`docs/product-scope.md`), not from a code read today. Confirm them in the app before release.
- Removed from the earlier draft:
  - "Linux mode" (not in the Play build, F4).
  - "Attach a photo or a screenshot". The composer takes photos from the camera app only (M7). Screenshots arrive through the share sheet (M5).
  - "Delete all data from Storage settings". The button is "Delete all app data" (D1).
  - "Cloud backup and phone transfer are off. Your data stays on this phone unless you export it." Replaced by the backup line. An in-app backup can be made, and the user chooses where it goes (B7).
- The listing says "Tether has no account and no server of its own". This matches D6 and section 1.7 of `facts.md`.
- Cost rows are stored in the local database (S1 in `facts.md`). "Tether shows the cost as it happens" is from the product scope, not a code read today.
- Check the final text against the slop list in `AGENTS.md` before it goes to Play.
- Screenshots, feature graphic, and icon are not in this draft. Blair checks the UI in the emulator.
- Play Console content rating, target audience, and data safety are in `data-safety.md` and `README.md`.
