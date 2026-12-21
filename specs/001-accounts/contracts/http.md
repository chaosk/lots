# Contract: Accounts

Bodies are JSON. Requests that change something must come from the LOTS address. Errors have a
`code` for the app and a `message` for people.

## Signing in

| Request | Purpose |
|---|---|
| `GET /auth/discord?return=/path` | Start signing in with Discord |
| `GET /auth/discord/callback` | Return from Discord. Problems lead to the page first asked for, with `?problem=<code>` |
| `POST /api/auth/email` | Send a link, with an optional `return` path. Always answers 202 unless a limit is reached or sending fails |
| `POST /api/auth/email/look` | Which address the code from a link is for, without using it. The page the link opens shows it |
| `POST /api/auth/email/confirm` | Use the code from a link. Answers with the person and the `return` path. One that adds an address works only for the account that asked |
| `POST /api/auth/guest` | Become a guest with a `displayName` and optional `pronouns`. Answers with the person |
| `POST /api/auth/sign-out` | Sign out this device. A guest is deleted |

`return` accepts only paths within LOTS. The addresses for
Discord, email and guests return 404 where the server doesn't offer them.

## Own account

| Request | Purpose |
|---|---|
| `GET /api/me` | ID, display name, pronouns, admin or not, guest or not, sign-in methods |
| `PATCH /api/me` | Change the display name, and the pronouns if they are sent. Blank ones are removed |
| `POST /api/me/methods/email` | Send a link to add an address |
| `GET /auth/discord/link` | Add Discord |
| `DELETE /api/me/methods/{id}` | Remove a method |
| `GET /api/me/devices` | List signed-in devices |
| `DELETE /api/me/devices/{id}`, `DELETE /api/me/devices` | Sign out one device, or all |
| `DELETE /api/me` | Delete the account, within 10 minutes of signing in. A guest can at any time |

## Admin

| Request | Purpose |
|---|---|
| `GET /api/admin/overview` | Numbers of members, new members, admins and blocked members, and whether sign-ups are open |
| `GET /api/admin/accounts?search=&show=&page=` | Find members by display name or ID. `show` is `all`, `admins` or `blocked`. Pages hold 25, newest first, with the total |
| `GET /api/admin/accounts/{id}` | One member, with the kinds of sign-in method, number of signed-in devices and when last seen |
| `DELETE /api/admin/accounts/{id}/devices` | Sign a member out everywhere. They can sign in again |
| `PATCH /api/admin/accounts/{id}` | Block, restore, or change admin status |
| `GET`, `PATCH /api/admin/settings` | See, pause or resume sign-ups |

Admins see display name, ID, status, guest or not, join date, last activity, number of devices and kinds of sign-in
method, but not email addresses or Discord names.

## Errors

| Status | Code | When |
|---|---|---|
| 400 | `discord_cancelled`, `discord_expired` | Only as a `problem` after returning from Discord |
| 401 | `signed_out` | Not signed in |
| 401 | `fresh_sign_in_needed` | Deleting an account, or adding or removing a sign-in method, without a recent sign-in. Adding Discord goes back to `/account?problem=fresh_sign_in_needed` instead |
| 403 | `blocked`, `not_admin`, `name_needed`, `sign_ups_paused` | As named |
| 403 | `wrong_origin` | A change was asked for from another site |
| 404 | `not_found` | No such address |
| 409 | `method_in_use`, `last_method`, `last_admin` | As named |
| 410 | `link_expired` | The link is used, replaced or too old |
| 422 | `invalid_request` | Something sent is missing or malformed. The message says what |
| 429 | `too_many_requests` | Includes when to try again |
| 500 | `server_error` | A fault in LOTS, described only in its log |
| 503 | `email_unavailable`, `discord_unavailable` | As named |

`blocked` and `sign_ups_paused` appear only after someone has proved that the address or Discord
identity is theirs.

## Settings

Read from environment variables: database address, public address, Discord client ID and secret,
SMTP address and sender, whether guests are allowed, and trusted proxies. The server refuses to start if a required
one is missing and names it, without printing secrets. Email, Discord and guests can each be
left out, which hides them, but not all three. `LOTS_DISCORD_URL` points at a stand-in for Discord, for tests only.
