# Contract: Browser and Server

Internal to LOTS for now. All bodies are JSON. Both sides use the same types: commands and views from
`lots-core`, and everything around them from `types/src/sessions.rs`.

## Identity

Every request needs a signed-in account, as defined by feature 001. Everything belongs to that
account. Requests for someone else's items return 404, the same as items that do not exist. This
includes requests from LOTS admins. Creating a session is the one exception: a code that is in use
is refused as taken, whoever has it.

| Who | Can do |
|---|---|
| Signed out | Nothing: 401 `signed_out` |
| Signed in without a display name | Nothing: 403 `name_needed` |
| Member | Import files, create sessions, and use their own |
| A session's storyteller | Every command in that session |

## HTTP

| Request | Purpose |
|---|---|
| `POST /api/packs`, `POST /api/scripts` | Check and save a file. Scripts name their pack |
| `GET /api/packs`, `GET /api/scripts` | List saved files |
| `GET /api/packs/{id}`, `GET /api/scripts/{id}` | What is in a file: `{ "entry", "content", "problems" }`. `content` is null for a script whose pack is gone, and for a file this version can't read, with its `problems` |
| `GET /api/packs/{id}/file`, `GET /api/scripts/{id}/file` | Download the file exactly as it was imported |
| `DELETE /api/packs/{id}`, `DELETE /api/scripts/{id}` | Remove from the list |
| `POST /api/example` | Save the example pack and script in the library. Returns `{ "pack", "script" }` |
| `POST /api/sessions` | Create a session: `{ "code": "k7mr-2xpd" }`. Returns it as in the list |
| `GET /api/sessions` | List sessions, newest first: code, script name, phase, players, winner, and when each will be deleted |
| `DELETE /api/sessions/{code}` | Delete a session |
| `GET /api/sessions/{code}/content` | The resolved script, or one without any characters if no files are chosen |
| `PUT /api/sessions/{code}/content` | Choose files: `{ "pack": "uuid", "script": "uuid", "confirmed": false }` |

Files are sent as text inside JSON: `{ "text": "..." }` for a pack, and `{ "text": "...", "pack": "uuid" }`
for a script. The answer is the library entry and any unsupported features. Importing the same file twice
keeps one entry.

A refused file returns 422 with every problem:

```json
{
  "code": "file_refused",
  "message": "This file can't be used. Nothing was saved.",
  "errors": [{ "path": "characters[3].team", "message": "No team called \"crw\" in this rules pack" }]
}
```

**Session codes** are tidied first, as described in [data-model.md](../data-model.md#session), so
`/sessions/K7MR-2XPD` finds `k7mr-2xpd`. A new session starts with the files its owner last chose.

**Choosing files** starts a new game with the same seats and names. If anything else would be lost, the
answer is 409 `confirm_first` until `confirmed` is true.

| Error | When |
|---|---|
| 422 `invalid_request` | A code that can't be used. `message` says why |
| 409 `code_taken` | The code is in use |
| 409 `too_many_sessions` | They have 3 sessions |
| 409 `library_full` | They have 100 files |
| 409 `confirm_first` | Choosing these files clears a game |
| 429 `too_many_requests` | More than 20 tries to create a session in an hour |

## WebSocket: `/api/sessions/{code}/live`

The server checks the device, the request's origin and the person's part in the session before
accepting, and checks the device and part again for every command. If the device is signed out, or the
account is blocked or deleted, it closes the connection within five seconds.

**Browser to server**

```json
{ "commandId": "uuid", "command": { "type": "closeVote", "nomination": "uuid" }, "acknowledged": [] }
```

**Server to browser**

| Message | When |
|---|---|
| `view` | On connecting, and whenever this viewer's view changes. Has the server's time as `now`, and `content`, which changes with the files, so the browser knows when to ask for them again. Numbered from 1 on each connection. The number never comes from the saved game's version, because gaps would show that something hidden changed |
| `accepted` | The change is saved |
| `warning` | Nothing happened. Lists warnings to acknowledge before sending again |
| `rejected` | Nothing happened. Gives a reason |

When the server closes the connection, the code says what to do:

| Code | Meaning |
|---|---|
| 4000 | Connect again. Another server has the session, or its files changed |
| 4001 | The device was signed out |
| 4004 | The session is deleted |

## Commands

- **Circle**: add, add an empty seat, remove, rename, move, swap, shuffle, clear
- **Setup**: choose characters, add or remove mutators, choose who gets a character, assign the rest at random, set bluffs
- **Seats**: set character (a traveller's character makes it a traveller's seat), alignment or final vote; mark, unmark or announce a death or return to life
- **Markers**: add, move, remove
- **Phase**: advance, go back
- **Night**: tick or untick a step
- **Votes**: nominate, set voter, close, cancel
- **Timer**: start, pause, extend, stop
- **Reveal**: start with a winner, reveal a seat, reveal the winner, cancel, finish

Circle commands are rejected while a vote is open. Until a session has files, everything but circle
and timer commands is rejected. Whether the circle can be changed right now is up to the browser
app, not the saved game.

## Reconnecting

The browser shows a read-only board while disconnected. On reconnecting it receives a full view,
then resends any unconfirmed command with the same ID, which cannot take effect twice.
