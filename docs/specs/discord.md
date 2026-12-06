# Discord connector (N2-01)

Status: built, in review, 2026-12-06 (P13-23 to P13-25). A live bot check is a device check. Covers issue #127 (N2-01). It reuses the `Connector` traits, the pairing rules, and the router from `docs/specs/connectors.md`. Read that file first. This file lists only what differs.

## 1. What this is

A person creates a Discord bot, pastes its token, and pairs one direct message (DM) chat with it. Tether then sends approval requests and run results to that DM, and the person can run tasks and tap Approve or Deny. It works only while the phone is online and Tether's service runs. There is no Tether server.

Telegram polls over HTTPS. Discord has no polling for new direct messages, so the core holds one Gateway WebSocket while the service runs. The rest is the same: the router, the commands, the pairing code, and the approval tokens do not change.

## 2. Scope

| In | Out |
|---|---|
| One bot per user, created by the user (decision Q7) | A hosted bot or relay |
| Paired DM chats only | Server channels, threads, group DMs, slash commands |
| Text, and Approve and Deny buttons | Files, voice, embeds, reactions |

## 3. Security rules

Rules 1 to 10 of `connectors.md` section 3 hold, with these changes and additions.

1. Rule 3, the token: the vault key is `connector-discord-token`. The token goes in an `Authorization: Bot <token>` header marked sensitive. It is never in a URL. No error, log line, or event holds it.
2. Rule 4, the network: REST goes to `https://discord.com/api/v10` only. The Gateway URL comes from `GET /gateway/bot` and from `resume_gateway_url`. Accept it only when it is `wss://` and its host is `gateway.discord.gg` or ends in `.discord.gg`. Refuse any other host. The HTTP client is `https_only` with no redirects and timeouts. The WebSocket uses the same bundled root certificates as the HTTP client.
3. Rule 8, output: Discord has no switch that turns off Markdown, so every message is sent inside a code block. The text is cut to 1,900 characters (Discord allows 2,000), and any run of three backticks inside it is replaced so the text cannot close the block. Every message carries `allowed_mentions: {"parse": []}` so nothing in file content can ping a person or a role, and the flag `SUPPRESS_EMBEDS` (4) so links do not unfurl.
4. Only a DM counts as private. A message with a `guild_id` is not private and gets no reply, unless it is `/pair` from a private chat. A message whose author is a bot is dropped before the router sees it, which also drops the bot's own messages.
5. Least privilege: the Gateway intent is `DIRECT_MESSAGES` (4096) and nothing else. The privileged `MESSAGE_CONTENT` intent is not requested, because Discord sends message content in DMs without it.
6. A button click carries `custom_id`: the approval token from rule 7, at most 100 characters. The core answers the click within 3 seconds with callback type 6 (`DEFERRED_UPDATE_MESSAGE`), then edits the message to show the answer and removes the buttons.
7. Gateway close codes 4004 (wrong token), 4010, 4011, 4012, 4013 and 4014 (intent not allowed) end the connection for good. The core shows an error and does not reconnect until the person acts. Every other close, a missed heartbeat ACK, op 7, and op 9 with `d: true` reconnect with Resume. Op 9 with `d: false` waits 1 to 5 seconds and runs a new Identify. Identify is limited to 1,000 a day, so connect attempts back off from 1 s to 60 s and never run in a tight loop.
8. REST 429: read `retry_after` (a number of seconds that can have a fraction) and return `RateLimited` with it rounded up to milliseconds. A 401 from any call means `InvalidCredentials`.

## 4. How it fits the trait

`ChatConnector::poll` takes a cursor and a wait. The Gateway pushes events, so the Discord connector owns a small task and a bounded queue (256 events; extra events are dropped and counted, like rule 9).

| Trait call | Discord behavior |
|---|---|
| `check` | `GET /users/@me`. The display name is the bot username. |
| `poll` | Starts the Gateway task on first use. Waits up to `wait` for the first queued event, then returns what is queued. The cursor is always `None`. A fatal close from rule 7 comes back from the next `poll` as an error. Cancelling stops the wait at once; the task keeps running. |
| `send` | `POST /channels/{id}/messages` with the code block, `allowed_mentions`, `flags`, and one row of buttons (at most 5, each label at most 80 characters). The chat id is the DM channel id. |
| `edit` | `PATCH /channels/{id}/messages/{id}` with the new text and an empty `components` list. |
| `ack` | The action id is `<interaction id>/<interaction token>`. `POST /interactions/{id}/{token}/callback` with type 6. |

Dropping the connector cancels the task and closes the socket.

## 5. Events from Discord

| Gateway event | Becomes |
|---|---|
| `MESSAGE_CREATE`, author not a bot | `Inbound::Message { chat: channel_id, private: guild_id is absent, text: content }` |
| `INTERACTION_CREATE`, type 3 | `Inbound::Action { chat: channel_id, action_id: "<id>/<token>", data: custom_id }` |
| `READY` | Saves `session_id`, `resume_gateway_url`, and the bot's own user id |
| Anything else | Ignored |

## 6. Setup the person follows

1. In the Discord Developer Portal, create an application, open Bot, and reset the token. Copy it.
2. Make a private server only you are in. Use the application's OAuth2 URL with the `bot` scope to add the bot to it.
3. Paste the token in Tether, then Test and save.
4. Tap Pair in Tether. In Discord, open a DM with the bot and send `/pair 123456`.

The bot and the person must share a server before Discord lets them DM, and the person's privacy setting must allow DMs from server members. Discord's docs do not state this rule, so it is a device check.

## 7. Where things live

| Part | Where |
|---|---|
| Discord client: REST, Gateway task, trait implementation | `tether-connectors` (`discord*.rs`) |
| Library | `tokio-tungstenite` 0.30 with `rustls-tls-webpki-roots`, in `tether-connectors` only (D78) |
| Runtime | `tether-ffi` `ConnectorRuntime`: one instance per chat service (`ConnectorRuntime.discord(...)` builds the Discord one), sharing the database and the vault. `save_token` and `clear` serve both kinds |
| Loop and service | The same foreground service as Telegram; it runs one loop per configured connector |
| Screens | Settings, Connectors, Discord (same layout as Telegram, different setup steps) |

## 8. Build order and checks

| Task | Owner | Done when |
|---|---|---|
| P13-23 Discord client | Luna | A fake HTTP layer and a fake WebSocket prove Hello, Identify, heartbeat, Resume, each fatal close code, event mapping, bot messages dropped, the output rules in section 3, and no token in any error or `Debug` text |
| P13-24 Runtime for Discord | Luna | `discord_*` methods and `poll_once` pass without the network, including fatal-close errors |
| P13-25 Discord screens and service | Haiku writes, Claude wires | Gradle checks pass. A live bot check is listed as a device check |

Device checks (not code): a real bot token, the DM and shared-server rule in section 6, an approval tap from another device's lock screen, and the Gateway surviving a network change and the screen off.
