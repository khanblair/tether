# MCP OAuth sign-in (P13-45)

Status: planned, 20 Dec 2026. Issue #316. Decision D102. Built on `feat/p13-42-mcp-limits`.
Follows the MCP authorization page of the 2026-07-28 draft (OAuth 2.1, RFC 9728, RFC 8414, RFC 7591, RFC 8707, RFC 8252, RFC 9207).

## 1. What this is

Many hosted MCP servers accept only an OAuth access token. Today Tether refuses them. After this task a person taps Sign in on the server, signs in on the server's own login page in the phone's browser, and Tether keeps the tokens.

## 2. Decisions (Blair, 20 Dec 2026)

| Question | Answer |
|---|---|
| How does the browser return to Tether? | A loopback redirect: `http://127.0.0.1:<port>/callback`. Tether listens on a random port for one request. The spec allows only localhost or HTTPS redirects, and Tether has no domain for verified app links. |
| How does Tether get a client ID? | Dynamic client registration (RFC 7591) when the login service offers it. Otherwise the person pastes a client ID and an optional secret. Client ID Metadata Documents are not built now. |
| Who starts a sign-in? | Only the person, by tapping Sign in. The agent never opens a browser. |
| One pull request? | Yes, with P13-42 to P13-44. |

## 3. Flow

1. A request to the server answers 401 with a `WWW-Authenticate: Bearer` challenge, and the saved server has no key header. The client raises `McpError::AuthRequired` with the parsed challenge (`resource_metadata`, `scope`, `error`). A 401 on a server that has a key keeps today's wrong-key text.
2. The person taps Sign in. The core runs `begin`:
   1. Read the protected resource metadata (RFC 9728) from `resource_metadata` in the challenge, else from `/.well-known/oauth-protected-resource` plus the server path, then without the path. It must list `authorization_servers`.
   2. Read the login service metadata (RFC 8414, then OpenID discovery) in the order the spec gives for an issuer with or without a path. The `issuer` in the document must equal the issuer used to build the URL. Every endpoint must be https. `code_challenge_methods_supported` must include `S256`, or Tether stops.
   3. Bind a listener on `127.0.0.1` with port 0. The redirect URI is `http://127.0.0.1:<port>/callback`.
   4. Get a client. A pasted client ID wins. Else register (RFC 7591) with `application_type` native, `token_endpoint_auth_method` none, `grant_types` authorization_code and refresh_token, `client_name` Tether, and the redirect URI. If the service has no registration endpoint and no client ID was pasted, `begin` returns `NeedsClientId` with the service host, and the person pastes one.
   5. Build the authorization URL: `response_type=code`, `client_id`, `redirect_uri`, `code_challenge` (S256 of a 32-byte verifier), `state` (32 random bytes), `resource` (the server URL without query or fragment and without a trailing slash), and `scope` (the challenge scope, else `scopes_supported`, else none).
   6. Return the sign-in id and the URL. The app opens the URL in the browser.
3. The browser redirects to the listener. The listener accepts one request, checks the path, and answers with a fixed page ("You can return to Tether"). The page never echoes a parameter. Then it stops.
4. The core checks the redirect: `state` equals, `iss` equals the issuer when present (RFC 9207, simple string compare), and `iss` is present when the metadata says `authorization_response_iss_parameter_supported`. On a mismatch the `error` parameter is not shown. A redirect with `error` ends the sign-in with a fixed message.
5. Token request: form post with `grant_type=authorization_code`, `code`, `redirect_uri`, `client_id`, `code_verifier`, `resource`, plus `client_secret` when one was pasted. The token type must be Bearer. The body is capped.
6. The core stores one credential record in the secret store (key `mcp-oauth-<server id>`): issuer, token endpoint, client ID, client secret if any, access token, refresh token if any, expiry, scope, and the resource origin.
7. The server shows Connected. Sign out deletes the record and calls the revocation endpoint if the metadata lists one (best effort).

## 4. Using the token

- A server with a credential record sends `Authorization: Bearer <access token>` on every request, over HTTP and SSE. The token is never put in a URL.
- Before a connect, a token that expires within 60 seconds is refreshed. A 401 in a session triggers one refresh (one refresh at a time per server) and one retry of the request.
- A new refresh token from the service replaces the old one in the secret store before the new access token is used.
- A refresh that fails with `invalid_grant`, `invalid_client`, or `unauthorized_client` deletes the tokens, unless another refresh already saved newer ones. A second 401 after a refresh sets the server to Needs sign in and keeps the record, so Sign in replaces it. A network failure leaves the tokens alone.
- A 403 with `insufficient_scope` shows "The server wants more permission. Sign in again." The next sign-in asks for the union of the old scope and the challenge scope.
- The record is bound to the resource origin. An edit that changes the scheme, host, or port of the saved URL deletes the record. A token is never sent to another origin, and the SSE `endpoint` rule from D101 applies on top.

## 5. Where things live

| Part | Place |
|---|---|
| Challenge parsing, `McpError::AuthRequired` | `tether-mcp` (`transport`, `protocol`, `modern`) |
| `OAuthHttp` trait and the reqwest implementation (https only, no redirects, 30 s limit, 64 KiB body cap) | `tether-mcp/src/oauth/http.rs` |
| Discovery, PKCE, authorization URL | `tether-mcp/src/oauth/{discovery,pkce,authorize}.rs` |
| Registration, token exchange, refresh | `tether-mcp/src/oauth/{registration,token}.rs` |
| Loopback listener | `tether-mcp/src/oauth/listener.rs` (needs the tokio `net` feature) |
| Credential record | `tether-mcp/src/oauth/credential.rs` |
| Flow, sign-in, sign-out | `tether-mcp/src/oauth/{flow,flow_helpers}.rs` |
| Token provider and the Bearer transport | `tether-mcp/src/oauth/transport.rs` |
| Secret store and status wiring | `tether-engine` MCP manager, `tether-ffi` (`mcp_oauth.rs`, `mcp_oauth_registry.rs`, `mcp_oauth_store.rs`) |
| Android screens | `app/tether/settings/mcp/` (sign-in row, client ID sheet) |

Every file stays at 400 lines or fewer. The Android app opens the URL with `Intent.ACTION_VIEW`, so no new library is added.

## 6. App calls

- `begin_mcp_sign_in(server_id, client_id, client_secret)` returns `Ready { sign_in_id, authorize_url }` or `NeedsClientId { host }`. It first connects once without a token to read the Bearer challenge (10 second limit). It refuses a stdio server and a saved URL that still holds a `${` placeholder.
- `wait_mcp_sign_in(sign_in_id)` waits (up to 10 minutes) for the redirect, exchanges the code, stores the record, and reconnects the open sessions. A second wait on the same id is `NotFound`.
- `cancel_mcp_sign_in(sign_in_id)` stops the listener and the wait. An unknown id is not an error.
- `sign_out_mcp_server(server_id)` revokes the token when the login service offers an endpoint, then always deletes the record.
- At most 4 sign-ins are pending at once. A fifth `begin` drops the oldest.
- The server list shows `needs_sign_in` for a server that answered 401 with a challenge, and `signed_in` is true while a record exists.
- New errors: `SignInFailed`, `SignInCancelled`, `SignInTimedOut`, `SignInDenied`. Each has a fixed text.

## 7. UI

- The server detail screen shows a Needs sign in row with a Sign in button, and Sign out on a connected one.
- The client ID sheet has two fields (client ID, secret) and says which host asks for them and which redirect address to register (`http://127.0.0.1/callback`).
- While the browser is open the row reads Waiting for you to finish in your browser, with Cancel.
- Strings go in `strings.xml` (sentence case, no em-dashes).

## 8. Agent rules

- `mcp_add_server` and `mcp_update_server` return "Saved. This server needs sign in. Ask the person to open Settings, MCP servers, and tap Sign in. Do not ask for a token." and keep the server saved and enabled. They never start a sign-in and never see a token.
- The tool texts stop saying that OAuth-only servers are refused.

## 9. Threats

| Threat | Rule |
|---|---|
| A rogue server names a login service on a private address | Every endpoint must be https. The metadata `issuer` must match. The person sees the login host in the browser. |
| A code or error is forged in the redirect | `state`, `iss`, one request, a fixed page, and no echo. |
| Another app on the phone connects to the listener | The listener takes one request, checks `state`, and closes. PKCE stops a stolen code. |
| A token goes to the wrong host | The record is bound to the origin. The header is added only when the request origin matches. |
| Tokens leak into logs or chat | They live only in the secret store and in a header. `Debug` output shows names only. |
| A refresh loop | One refresh at a time per server, one retry per request. |

## 10. Not built

Client ID Metadata Documents, step-up beyond the union rule, signing in several accounts to one server, and an Android app link redirect.
