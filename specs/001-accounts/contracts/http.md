# Contract: Accounts

Bodies are JSON. Requests that change something must come from the LOTS address. Errors have a
`code` for the app and a `message` for people.

## Signing in

| Request | Purpose |
|---|---|
| `GET /auth/discord?return=/path` | Start signing in with Discord |
| `GET /auth/discord/callback` | Return from Discord |
| `POST /api/auth/email` | Send a link. Always answers 202 unless a limit is reached or sending fails |
| `POST /api/auth/email/confirm` | Use the code from a link |
| `POST /api/auth/sign-out` | End this session |

`return` accepts only paths within LOTS.

## Own account

| Request | Purpose |
|---|---|
| `GET /api/me` | ID, display name, admin or not, sign-in methods |
| `PATCH /api/me` | Change the display name |
| `POST /api/me/methods/email` | Send a link to add an address |
| `GET /auth/discord/link` | Add Discord |
| `DELETE /api/me/methods/{id}` | Remove a method |
| `GET /api/me/sessions` | List signed-in devices |
| `DELETE /api/me/sessions/{id}`, `DELETE /api/me/sessions` | Sign out one device, or all |
| `DELETE /api/me` | Delete the account |

## Admin

| Request | Purpose |
|---|---|
| `GET /api/admin/accounts?search=` | Find members by display name or ID |
| `PATCH /api/admin/accounts/{id}` | Block, restore, or change admin status |
| `PATCH /api/admin/settings` | Pause or resume sign-ups |

Admins see display name, ID, status and join date, but not email addresses or Discord names.

## Errors

| Status | Code | When |
|---|---|---|
| 401 | `signed_out` | No valid session |
| 401 | `fresh_sign_in_needed` | Deleting an account without a recent sign-in |
| 403 | `blocked`, `not_admin`, `name_needed`, `sign_ups_paused` | As named |
| 409 | `method_in_use`, `last_method`, `last_admin` | As named |
| 410 | `link_expired` | The link is used, replaced or too old |
| 429 | `too_many_requests` | Includes when to try again |
| 503 | `email_unavailable`, `discord_unavailable` | As named |

`blocked` and `sign_ups_paused` appear only after someone has proved that the address or Discord
identity is theirs.

## Settings

Read from environment variables: database address, public address, Discord client ID and secret,
SMTP address and sender, first admin, and trusted proxies. The server refuses to start if a required
one is missing and names it, without printing secrets. Discord can be left out, which hides its
button.
