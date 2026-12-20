# Privacy policy

Tether has no server and no account. This policy says what the app keeps on your phone, what can leave it, and how to delete it. Effective 6 December 2026.

## Who this covers

This policy covers the Tether Android app and this website. The app has two builds: the Google Play build, package `io.github.khanblair.tether`, and the full build from GitHub Releases, package `io.github.khanblair.tether.full`. The developer is Akandwanaho Blair, who publishes Tether under the GitHub account `khanblair`.

It does not cover the services you connect to Tether, such as your model provider, GitHub, Telegram, Discord, or Google. Their own policies apply to what you send them.

## The short version

- Tether has no server and creates no account. The developer receives none of your data.
- The app has no ads, no analytics, and no crash report upload.
- Data leaves your phone only when you use a feature that needs it. It goes to a service you chose, over HTTPS.
- Your keys and tokens are encrypted with a key in the Android Keystore.
- You can delete everything the app holds from Settings.

## What stays on your phone

- **Projects.** Project files live in private app storage, or in a folder you choose in the full build.
- **Sessions.** Chat sessions, messages, tool calls, token counts, and cost are in a local database. The app does not encrypt the database. Android device encryption applies.
- **Keys and tokens.** Your model provider keys, your GitHub token, and connector tokens are encrypted with a key in the Android Keystore. They are never written in plain text.
- **Memory.** Memory notes, a vault of Markdown notes, skills you install, and the checkpoints used for rewind.
- **Crash report.** The last crash report is kept in a local file. It is never sent anywhere.
- **Photos.** A photo you take for an attachment waits in the app cache. Android may clear the cache.
- **Logs.** A log file of app activity in app storage. Tether removes your saved keys and GitHub token from log lines before it writes them. The log is never uploaded. You can export it yourself, so review it before you share it.

## What can leave your phone

Tether sends data only when you use a feature that needs it. Every address below uses HTTPS.

| Destination | When | What is sent |
|---|---|---|
| Your model provider: `api.anthropic.com`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.deepseek.com`, or `openrouter.ai` | You send a turn, list models, or check a key | Your prompt, the project instructions, files the agent read, tool results, and images you attach (only to models that accept images). Your key is the credential |
| The same provider, for web search | You turn on web search for a session | The search query |
| `api.github.com` and `github.com` | You sign in, use GitHub features, or clone, fetch, or push | Your GitHub token, repository names, pull request text, and git data |
| `codeload.github.com` | You install a skill from a GitHub address you typed | A request for a ZIP file |
| A public web page | The agent calls its fetch tool | The page address, as a GET request from your phone |
| `api.telegram.org` | The Telegram connector is on | Approval prompts, run status, and short excerpts of replies. You receive the messages you send to your bot |
| `discord.com` and `gateway.discord.gg` | The Discord connector is on | The same, in direct messages |
| `oauth2.googleapis.com`, `openidconnect.googleapis.com`, `www.googleapis.com`, and `sheets.googleapis.com` | You sign in to Google, or the agent uses a Google tool | The sign-in and sign-out requests, a request for your account email, and the Drive and Sheets requests, with the text the agent writes |
| An MCP server you added | The agent calls one of its tools | The tool arguments and context, to the https address you typed |
| `api.github.com` (full build only) | About every 12 hours, and when you open About | The app name and your phone's CPU types, to look for a newer release. No personal data |

The provider you choose keeps and uses what it receives under its own policy. Tether cannot change that.

More details:

- **Web pages.** Fetching a page is a tool call. Your permission mode decides whether Tether asks first. The page text goes to your model provider as a tool result.
- **MCP servers.** A remote server must use https. A server that runs a command on your phone runs only after you confirm the exact command.
- **Updates.** The Google Play build makes no update request.
- **Voice input.** Tether uses the speech recognizer built into your phone. It does not record or send audio itself. Your phone maker or Google provides the recognizer, and its own policy covers the audio.
- **Telegram, Discord, and Google.** See the next two sections.

Tether does not send your data to the developer, or to any advertising or analytics company.

## Telegram and Discord

These connectors are optional and off until you set one up. You create your own bot and paste its token into Tether.

- **Telegram** traffic goes to `api.telegram.org`. **Discord** traffic goes to `discord.com` and Discord's gateway at `gateway.discord.gg`.
- Tether receives the messages you send to your bot. It sends approval prompts, run status, and short excerpts of the agent's replies. Telegram bot chats are not end-to-end encrypted.
- The bot token is encrypted in the Android Keystore. Tether stores the identifier of the chat or channel you paired in a table of linked chats. The text of a task you send becomes part of the session history in the local database.
- Text you send to start a task becomes part of the session, so it goes to your model provider like any other prompt.
- Disconnecting removes the token and the paired chats from your phone. It does not tell Telegram or Discord, so revoke the token in BotFather or the Discord Developer Portal as well.

## Google user data

The Google Workspace connector is optional. It stays off until you sign in with your Google account. A longer description is on the page [Tether and Google Workspace](../connectors/google/).

**What Tether asks Google for.**

- `https://www.googleapis.com/auth/drive.file`: per-file access, which Tether uses only for files it creates in your Google Drive. It does not give access to the rest of your Drive.
- `openid` and `email`: to show which Google account is connected.

**What Tether does with it.** When you ask the agent to, Tether creates Docs, Sheets, and text files in your Drive, and reads and updates the files it created. It reaches only files that Tether created. It uses Google data only to provide that feature to you. It never uses Google data for advertising and never sells it. Tether does not train any model on it. Tether has no server, so the developer never receives it.

**Where it goes.** What the agent reads from Google becomes part of the session. It goes to the model provider you chose, so that the agent can answer you. That provider handles it under its own terms, including any rules about training, so choose a provider whose terms suit you. Google data goes nowhere else.

**Where it is kept.**

- The sign-in token and your account email are encrypted with a key in the Android Keystore, on your phone.
- The short-lived access token stays in memory.
- Text the agent reads or writes is saved in the session history on your phone.

**How to delete it and revoke access.**

- In Tether, open Settings, then Connectors, then Google Workspace, and choose Disconnect. Tether asks Google to revoke the token, then deletes the token and your account email from the phone, even if Google cannot be reached.
- You can also remove Tether in [your Google Account permissions](https://myaccount.google.com/permissions).
- Session history that holds text from Google stays until you delete the session or use Delete all app data.

**Limited Use.** Tether's use and transfer to any other app of information received from Google APIs will adhere to [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

## Permissions

- **Internet.** To reach your provider, GitHub, connectors, MCP servers you add, and web pages the agent fetches.
- **Network state.** To show whether you are online, and to pause runs while offline.
- **Biometric.** To show a saved key, to check you before a session switches to Bypass mode, and to lock the app if you turn that on.
- **Microphone.** For voice input only, when you tap the microphone.
- **Notifications.** To show approval requests and run status. Optional.
- **Foreground service.** To keep a run going while the screen is off.
- **Boot and time-change receiver.** To re-arm scheduled tasks you set up.

Tether has no camera permission. The system camera app takes a photo that you attach. The app does not ask for location, contacts, or calendar permissions, and it does not read your advertising ID. The Google Play build asks for no storage permission. The full build, from GitHub Releases, also asks to install packages (to install its own updates) and for all-files access (for project folders outside the app).

## Deleting your data

Open Storage, then the Danger zone, then Delete all app data. Type `delete` when asked, then tap Delete everything. Tether deletes its private data on the phone, including projects in the app, chat history, rewind data, memory, vault notes, skills, settings, and saved keys. Then the app closes.

It does not remove your GitHub repositories, or any backup or ZIP file you saved. It keeps projects in a folder you chose unless you turn on the switch in the same sheet that also deletes those folders. Uninstalling the app removes its private files and keeps the project folders you chose, your backups and ZIP files, and your keys at the services that issued them, so revoke those keys there.

Data held by a model provider, GitHub, Telegram, Discord, or Google is deleted through that service.

## Backups

Android cloud backup and device-to-device transfer are off for Tether. You can make a backup file in the app. You choose whether to include chat history, and whether to protect the file with a passphrase. A backup with a passphrase is encrypted, and you cannot open it without the passphrase. The file is saved where you choose. Tether does not upload it.

## Security

All network traffic uses HTTPS. The app refuses cleartext traffic, except for the preview server on your phone. You can require a biometric check before a saved key is shown, lock the app, and hide Tether in screenshots and recent apps. No security measure is perfect, so use a strong device lock. More on the [security page](../security/).

## This website

The website is static pages hosted by GitHub Pages. It sets no cookies and runs no analytics or ads. It loads its fonts and scripts from its own address. It stores one value in your browser, your theme choice (system, light, or dark). GitHub receives your request to load a page and handles it under its own privacy statement.

## Children

Tether is for developers and is not directed at children. The developer does not knowingly collect data from children.

## Your choices

Tether holds no personal data about you on any server, so there is nothing for the developer to export or erase. Use the controls in the app described above, and the controls of the services you connect.

## Changes

If this policy changes, the new version will be published at this address with a new effective date.

## Contact

Open an issue at [github.com/khanblair/tether/issues](https://github.com/khanblair/tether/issues), or message the developer through the GitHub account `khanblair`. Do not post secrets or private data in a public issue.
