# Contract: Rooms

Extends the [board's API](../../002-storyteller-board/contracts/api.md). Every request needs a
signed-in account with a display name.

## HTTP

| Request | Who | Purpose |
|---|---|---|
| `GET /rooms/{code}` | anyone | The same page for every code |
| `POST /api/rooms/{code}/enter` | any member | Enter as a spectator, or return to the room. Answers with the room ID |
| `GET /api/rooms` | any member | Rooms they are in, with their part |
| `PATCH /api/rooms/{id}` | storyteller | Change the code. `code_taken` as in feature 002 |
| `GET /api/rooms/{id}/content` | anyone in the room | The script, for everyone alike |
| `PATCH /api/me/vote-settings` | any member | Speed and countdown |

| Status | Code | When |
|---|---|---|
| 404 | `not_found` | Wrong, replaced or deleted code, or a room the person is not in |
| 403 | `room_locked` | The code is right, but the room is locked to newcomers |
| 403 | `removed_from_room` | A storyteller removed this person |
| 409 | `room_full`, `too_many_rooms` | A limit is reached |

Attempts to join are limited to 30 per hour for each account.

`POST /api/auth/email` gains an optional `return` path within LOTS, used after the link is confirmed.

## WebSocket: `/api/rooms/{id}/live`

Open to anyone in the room. The checks from feature 002 apply to every message.

**Browser to server**: as in feature 002, plus

```json
{ "ping": 1718000000123 }
```

**Server to browser**

| Message | Who | Contents |
|---|---|---|
| `view` | each person | `board` (with `readOnly` for a spectator with access), `player` or `spectator`, and its number on this connection |
| `accepted`, `warning`, `rejected` | the sender only | As in feature 002. Only storytellers get warnings |
| `pong` | the sender only | The number sent, and the server's time |
| `chat` | spectators, storytellers | New messages. On entering, spectators get the last 5 minutes, and storytellers the last 200 of this game |
| `goodbye` | the person going | `signed_out`, `removed`, `storyteller_gone` or `room_closed`. The connection closes, and the browser shows why and does not reconnect |

A change of part or board access sends a `view` of the new kind. The browser then discards everything from the old one.

Messages from a browser are limited to 16 KB each and 10 per second, with short bursts allowed.

## Commands

| Who | Commands |
|---|---|
| Storyteller | All from feature 002, with live votes: start, pause, resume, restart, cancel, set anyone's vote |
| | Send out characters; free a seat; lock, unlock; remove a person, let them back in |
| | Agree to, decline or withdraw board access for a spectator |
| | Invite a storyteller, withdraw an invitation; step down; start another game |
| Player | Raise or lower own hand; set own character or alignment; note on a seat; leave the seat |
| Spectator | Sit in a seat; ask to see the board, or withdraw the request |
| Spectator, storyteller | Send a chat message |
| Anyone in the room | Accept or decline an invitation to them |
| Owner | Delete the room, over HTTP as in feature 002 |

A command outside the sender's part is rejected with `not_allowed`, whatever the state of the game.

There is no command for leaving the room: closing the connection does it. While no storyteller is
connected, every view says when the room will be deleted.

Sending out characters twice is rejected. Assigning characters again allows it again.
