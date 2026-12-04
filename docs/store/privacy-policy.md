# Tether privacy policy (draft)

> DRAFT for Blair. Not published. Blair must review it, fill in the placeholders in square brackets, and host it at a public address before Google Play review. Every statement here must match `facts.md`. Open decisions are in `README.md`.

Effective date: [DATE]
Developer: [DEVELOPER NAME]
Contact: [CONTACT EMAIL]

**1. What this policy covers**

This policy covers the Tether Android app, package `io.github.khanblair.tether` (Google Play build), and the full build from GitHub Releases, which uses the package `io.github.khanblair.tether.full`. It does not cover the AI providers, GitHub, or other services you connect. Their own privacy policies apply to what you send them.

**2. Tether has no servers and no accounts**

Tether does not have a server, does not create accounts, and does not collect your data. The developer does not run analytics, advertising, or crash reporting that sends data anywhere. The app works on your phone.

**3. What the app stores on your phone**

- Your projects. Project files live in private app storage, or in a folder you choose.
- Chat sessions, messages, tool calls, token counts, and cost, in a local database. The database is not encrypted by the app. Android's device encryption applies.
- Your API keys and GitHub token. They are encrypted with a key in the Android Keystore. They are never written in plain text.
- Agent memory notes, a vault of Markdown notes, skills you install, and checkpoints used for rewind.
- The last crash report, in a local file. It is never sent anywhere.
- Photos you take for an attachment, in the app cache. Android may clear the cache.
- A log file of app activity, in app storage. Tether removes your saved keys and GitHub token from log lines before it writes them. You can export the log file yourself from Storage in Settings. [Blair to confirm what else the log holds.]

**4. What leaves your phone, and where it goes**

Tether sends data only when you use a feature that needs it.

- **Model provider you choose** (Anthropic, OpenAI, Google Gemini, DeepSeek, or OpenRouter). Your prompts, the project instructions, the files the agent reads, tool results, and images you attach go to the provider you picked, over HTTPS, using your API key. Images are sent only when the model you chose accepts images. The provider's policy governs what it keeps.
- **Web search from the model provider.** When you turn on web search for a session, your search query goes to the provider you chose. Sources come back to the app. The provider's policy governs what it keeps.
- **GitHub**, when you sign in or use GitHub features. Your GitHub token and the requests for repositories, pull requests, and Actions go to GitHub, over HTTPS. GitHub's policy governs what it keeps.
- **Web pages**, when the agent fetches a public web address. The request goes to that website. The page text goes to your model provider as a tool result. Fetching a page needs your approval, unless you use Bypass mode. [Blair to confirm the approval rule.]
- **MCP servers you add**, when the agent uses one. The tool arguments go to the server address you typed. The server address must use HTTPS.
- **Command you confirm** (MCP stdio servers). A server that runs a command on your phone runs only after you confirm the exact command. [Blair to confirm whether stdio MCP servers exist in the Play build.]
- **GitHub, for app updates** (full build only). The full build checks GitHub for a newer release about once every 12 hours, and when you open the About screen. This request has no personal data. The Play build makes no update request.
- **Speech recognition.** Voice input uses the speech recognizer built into your phone. Tether does not record or send audio itself. The recognizer is provided by your phone maker or Google and follows its own policy.

Tether does not send your data to the developer, or to any advertising or analytics company.

**5. Services you choose**

You pick the model provider, and you decide whether to connect GitHub, MCP servers, or web search. Those services are third parties. Their use of your data follows their own privacy policies and terms. You can remove a key in the app. You can sign out of GitHub in the app.

**6. Permissions**

- Internet: to reach your provider, GitHub, MCP servers you add, and web pages the agent fetches with your approval.
- Network state: to show whether you are online, and to pause runs while offline.
- Biometric: to show a saved key, to check you before a session switches to Bypass mode, and to lock the app, if you turn that on.
- Microphone: for voice input only, when you tap the microphone.
- Notifications: to show approval requests and run status. Optional. Tether runs without this permission.
- Foreground service: keeps a run going while the screen is off.
- Boot and time-change receiver: re-arms scheduled tasks you set up.

Tether does not get a camera permission. The system camera app takes a photo that you attach.

Tether does not request an exemption from battery optimization. The battery screen opens your phone's battery settings and shows guidance for your phone. You decide what to change.

**7. Deleting your data**

Open Storage, then the Danger zone, then "Delete all app data". Type `delete` when asked, then tap "Delete everything". Tether deletes its private data on the phone, including projects in the app, chat history, Rewind data, memory, vault notes, skills, settings, and saved keys. Then the app closes. It does not remove projects in a folder you chose, your GitHub repositories, or any backup or ZIP file you saved. Uninstalling the app removes its app-private files. [Blair to confirm whether uninstalling also removes the saved keys from the Keystore.] Data held by a model provider or GitHub must be deleted through that service.

**8. Backups**

Android cloud backup and device-to-device transfer are off for Tether. You can make a backup file in the app. You choose whether to include chat history, and whether to protect the file with a passphrase. The file is saved where you choose. A backup protected with a passphrase is encrypted. You cannot open it without the passphrase. Keep the backup file safe. Tether does not upload it.

**9. Security**

All network traffic uses HTTPS. The app refuses cleartext traffic, except for the local preview server on this phone. Your keys are encrypted with the Android Keystore. You can require a biometric check before a key is shown. You can also turn on "Hide Tether in screenshots and recent apps" in Settings, Privacy. It is off by default. No security measure is perfect. Use a strong device lock.

**10. Children**

Tether is for developers and is not directed at children. We do not knowingly collect data from children. [Blair to confirm the target age group.]

**11. Changes**

If this policy changes, the new version will be published at the same address with a new effective date.

**12. Contact**

[CONTACT EMAIL]
