# Contract: Sessions

Extends the [board's API](../../002-storyteller-board/contracts/api.md). Every request needs a
signed-in account with a display name.

## HTTP

| Request | Who | Purpose |
|---|---|---|
| `GET /sessions/{code}` | anyone | The same page for every code |
| `POST /api/sessions/{code}/enter` | any member | Enter as a spectator, or return to the session. Answers `{ "id": … }` |
| `GET /api/sessions` | any member | Sessions they are in, with their `part` and whether they are the `owner` |
| `PATCH /api/sessions/{id}` | storyteller | Change the code, as `{ "code": … }`. `code_taken` as in feature 002 |
| `DELETE /api/sessions/{id}` | owner | Delete the session |
| `GET /api/sessions/{id}/content` | anyone in the session | The script, for everyone alike |
| `PUT /api/sessions/{id}/content` | storyteller | Choose other files, as in feature 002 |
| `GET`, `PATCH /api/me/vote-settings` | any member | `{ "perSeatMs": 700, "countdown": true }` |

A code is only for entering. Everything after that uses the session's ID, so changing the code never
disturbs the people inside.

| Status | Code | When |
|---|---|---|
| 404 | `not_found` | Wrong, replaced or deleted code, or a session the person is not in |
| 403 | `removed_from_session` | A storyteller removed this person |
| 409 | `session_full`, `too_many_sessions` | A limit is reached |

Attempts to join are limited to 30 per hour for each account.

`POST /api/auth/email` gains an optional `return` path within LOTS. Confirming the link answers with
the same path, and the page goes there.

Pages are sent with `Referrer-Policy: same-origin`, because their addresses can hold a session's code.

## WebSocket: `/api/sessions/{id}/live`

Open to anyone in the session. The checks from feature 002 apply to every message.

**Browser to server**: as in feature 002, plus

```json
{ "ping": 1718000000123 }
{ "id": "…", "to": { "type": "everyone" }, "text": "Hello" }
```

A message's ID is chosen by the browser and answered like a command's. `to` is `everyone`,
`spectators`, `player` with `person`, or `teller` with `person` for a storyteller other than the writer. Feature 006 accepts `player` from a player only for
the players beside them ([006 contract](../../006-neighbour-text/contracts/text.md)).

**Server to browser**

| Message | Who | Contents |
|---|---|---|
| `view` | each person | `view` of type `storyteller` (with `managing` only for storytellers, and not for a spectator with access), `player` or `spectator`; its `number` on this connection; the session's `code` now |
| `changes` | each person | What changed in their `view` since the last one on this connection, numbered with the views: a list of `set` (a `path` of keys and list places, and a `value`; at the end of a list, it adds), `remove` (a map's key) and `shorten` (a list, to `length`). The first message on a connection is a whole `view`, as is any after the code or the files change, or when the changes would be large. A browser that can't apply them connects again |
| `accepted`, `warning`, `rejected` | the sender only | As in feature 002. Only storytellers get warnings |
| `pong` | the sender only | The number sent, and the server's time |
| `chat` | those each message is for | `messages`, each with `id`, `talk`, `from`, `name`, `with`, `text` and `at`. `talk` has the same values as `to` and says in which conversation the reader sees it; `with` is the other person's name. What two players write to each other has `talk` `between`, with `one` and `other`, for storytellers, and `with` then names both. With `afresh`, they replace all earlier ones: everyone gets the last 5 minutes, and storytellers the last 500 of this game |
| `passed` | everyone | A message between two players: the seats `from` and `to`, and its `length` |

Messages to players and spectators are padded with spaces to a multiple of 256 characters.

The server closes a connection with one of these codes. After any but the first, the browser shows
why and does not reconnect.

| Code | Why |
|---|---|
| 4000 | Connect again: the files changed, or the browser fell behind |
| 4001 | The device was signed out |
| 4003 | A storyteller removed this person |
| 4004 | The session was deleted |
| 4005 | No storyteller came back in time |
| 4006 | This person has the session open in more than 5 places |

A change of part or board access sends a `view` of the new kind. The browser then discards everything from the old one.

Messages from a browser are limited to 16 KB each and 10 per second, with short bursts allowed.

## Commands

| Who | Commands |
|---|---|
| Storyteller | All from feature 002, with live votes: start, pause, resume, restart, cancel, set anyone's vote |
| | Free a seat; remove a person, let them back in |
| | Agree to, decline or withdraw board access for a spectator |
| | Invite a storyteller, withdraw an invitation; step down; start another game |
| Player | Raise or lower own hand; set own character or alignment; note on a seat; leave the seat |
| Spectator | Sit in a seat; ask to see the board, or withdraw the request |
| Spectator, storyteller | Write to spectators |
| Player, storyteller | Write to everyone |
| Player | Write to any other player, or to each storyteller |
| Storyteller | Write to any player, or to each other storyteller |
| Anyone in the session | Accept or decline an invitation to them |
| Owner | Delete the session, over HTTP as in feature 002 |

A command outside the sender's part is rejected with `not_allowed`, whatever the state of the game.

There is no command for leaving the session: closing the connection does it. While no storyteller is
connected, every view says when the session will be deleted.

Assigning characters sends them too. Sending is only for players who sat down afterwards, and is rejected
when there are none.
