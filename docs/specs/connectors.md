# Chat connectors: the `Connector` trait and Telegram (N1-01)

Status: built, in review, 2026-12-06 (P13-17 to P13-20). Covers issue #125 (N1-01). Discord (#127, N2-01) reuses this design.
Decisions: D12 (connectors after v1 on one trait), Q7 (user-created bots only), the product-scope table in section 7.

## 1. What this is

A person pastes a Telegram bot token. Tether then sends approval requests and run results to a private chat with that bot. The person can send a task to a project, ask for status, and tap Approve or Deny. It works only while the phone is online and Tether's service runs. There is no Tether server.

## 2. Where things live

The core owns the protocol and the rules. The app owns the loop and the screens. This is the same split as scheduled runs.

| Part | Where | Job |
|---|---|---|
| `Connector`, `ChatConnector` traits, message types | `tether-connectors` | One interface for every connector. `Connector` has an id and `check`. `ChatConnector` adds `poll`, `send`, `ack`. A tool-providing flavor arrives with Google (#129). GitHub stays where it is. |
| Pairing, router, rate limit | `tether-connectors` | Pure functions. Turn one inbound event into zero or more actions. No network. |
| Telegram client | `tether-connectors` | Bot API over HTTPS with `getUpdates` long polling. |
| Linked chats | `tether-store` (migration 0026) | Table `connector_links`. |
| Runtime | `tether-ffi` `ConnectorRuntime` | Token, status, pairing code, `poll_once`, `send`. |
| Loop and service | `android/app` | A foreground service calls `poll_once` in a loop and runs the actions. |
| Screens | `android/app` | Settings, Connectors, Telegram. |

## 3. Security rules (the part that must not slip)

1. Only a paired private chat can do anything. A message from any other chat gets no reply and is dropped. The only exception is `/pair <code>` with a live code. Groups and channels are ignored.
2. The pairing code is six digits from a secure random source, shown only inside the app, valid for 10 minutes, single use. Five wrong codes lock pairing for 15 minutes. The compare takes constant time.
3. The bot token lives in the secret vault under `connector-telegram-token` (vault keys allow only `a-z`, `0-9`, `-` and `_`). It is registered with the redactor. No log line, error, or event holds it, and no URL that holds it is ever printed (strip the URL from HTTP errors).
4. All traffic is HTTPS to `api.telegram.org`, with the HTTP client set to `https_only`, no redirects, and timeouts.
5. A session started from chat runs in Ask mode. Never Auto or Bypass, whatever the project default is. The first message is marked "via Telegram" in the transcript.
6. An approval from chat uses the same answers as a notification action (`approve_from_notification`, `deny_from_notification`). Never "always allow". The message shows the tool and the exact target before the buttons.
7. Button data is a short random token that maps to one pending approval in memory. It never holds a session id, a call id, a path, or a command. A token works once and expires with the approval.
8. Everything sent out goes through the redactor and is cut to 3,500 characters (Telegram allows 4,096). Messages go out as plain text, with no `parse_mode`, so file content cannot change the formatting.
9. At most 20 inbound events per minute per chat. Extra events are dropped and counted.
10. A conflict reply (409, another poller uses the token) stops the loop and shows an error. It does not retry in a loop. Other errors back off from 1 s up to 60 s.

## 4. Commands (the router)

Only for a paired chat. Names are lowercase. Anything else gets the help text.

| Input | Action |
|---|---|
| `/help` | Reply with the list. |
| `/projects` | Reply with project names, numbered. |
| `/status` | Reply with running sessions and pending approvals (count and titles). |
| `/run <project number or name> <task>` | Start a session in that project in Ask mode and send the task. Reply with the session title. |
| `/stop` | Stop the session that this chat started last. |
| Callback `ok:<token>` or `no:<token>` | Answer the pending approval. Edit the message to show the answer. |

Out of scope for v1.1: free chat into a running session, files, voice, groups.

## 5. Events sent to the chat

When a chat is paired and the "Send to Telegram" switch is on: an approval request (title, tool, exact target, buttons), a turn finished (status and the first 500 characters of the last reply), a turn failed (the plain reason), and a budget pause. Sessions started by the person in the app also send these. Nothing else.

## 6. Database

`0026_connector_links.sql`: `connector_links(connector TEXT NOT NULL, chat_id TEXT NOT NULL, label TEXT NOT NULL, paired_at_ms INTEGER NOT NULL, last_seen_ms INTEGER, PRIMARY KEY (connector, chat_id))`. A backup includes the table, never the token.

## 7. App screens

Settings, Connectors, Telegram. Steps for BotFather (three lines). A secret field for the token and a Test and save button (`getMe` shows the bot name). A Pair button that shows the six-digit code with a countdown and "Send `/pair 123456` to your bot". The paired chats with Unpair. A switch to run the connector service. One status line: running, last poll time, or the last error. A plain line: "Works only while this phone is online and Tether's service is running."

The service is a foreground service with a low-importance notification ("Chat connectors on"). It runs one poll loop for each connector the person switched on, and stops when no connector is on. Approvals and results from every session go to every running connector.

The service starts when the app opens and the switch is on. There is no boot receiver, so after a restart of the phone the person opens Tether once. An approval answered in the app, or from a notification, edits the chat's message to say so (`answered_in_app`), and a tapped button in the chat edits its own message to show the answer. `/status` reads the pending approvals from the runtime. The status line reads a typed error kind (`BadToken`, `Conflict`, `NoNetwork`, `Other`), so the screen needs no parsing of text.

## 8. Build order and checks

| Task | Owner | Done when |
|---|---|---|
| P13-17 Traits, types, pairing, router, store table | Luna, Sol reviews | Tests prove each rule in section 3 that is pure (1, 2, 7, 9) and each command in section 4. |
| P13-18 Telegram client | Luna, Sol reviews | A fake HTTP layer proves poll parsing, send, ack, error mapping, no token in any error text, https only. |
| P13-19 `ConnectorRuntime` and events | Luna, Sol reviews | `poll_once`, pairing, status, and outbound formatting with redaction are tested without the network. |
| P13-20 App screens and service | Haiku writes, Claude wires | Gradle checks pass. A live bot check is listed as a device check. |

Device checks (not code): a real bot token, a pairing round trip, an approval tap from the lock screen of another device, and the service surviving the screen off.
