# Contract: Browser and Server

Internal to LOTS for now. All bodies are JSON. The exact types live in `lots-core`, which both
sides use.

## Identity

Every request needs a signed-in account, as defined by feature 001. Everything belongs to that
account. Requests for someone else's items return 404, the same as items that do not exist. This
includes requests from LOTS admins.

| Who | Can do |
|---|---|
| Signed out | Nothing: 401 `signed_out` |
| Signed in without a display name | Nothing: 403 `name_needed` |
| Member | Import files, start games, and use their own |
| A game's storyteller | Every command in that game |

## HTTP

| Request | Purpose |
|---|---|
| `POST /api/packs`, `POST /api/scripts` | Check and save a file. Scripts name their pack |
| `GET /api/packs`, `GET /api/scripts` | List saved files |
| `DELETE /api/packs/{id}`, `DELETE /api/scripts/{id}` | Remove from the list |
| `POST /api/games` | Start a game from a pack and script |
| `GET /api/games` | List games, to resume one or see its result |
| `GET /api/games/{id}/content` | The resolved script. Sent once, then cached |
| `DELETE /api/games/{id}` | Delete a game |

A refused file returns 422 with every problem:

```json
{ "errors": [{ "path": "roles[3].team", "message": "No team called \"crw\" in this rules pack" }] }
```

An accepted file returns its ID and any unsupported features.

`PUT /api/games/{id}/content` replaces a game's files. It clears the game and keeps its ID, after
confirmation.

## WebSocket: `/api/games/{id}/live`

The server checks the session, the request's origin and the person's part in the game before
accepting, and checks the session and part again for every command. If the session ends, or the
account is blocked or deleted, it closes the connection within five seconds.

**Browser to server**

```json
{ "commandId": "uuid", "command": { "type": "closeVote", "nomination": "uuid" }, "acknowledged": [] }
```

**Server to browser**

| Message | When |
|---|---|
| `view` | On connecting, and whenever this viewer's view changes. Numbered from 1 on each connection. The number never comes from the saved game's version, because gaps would show that something hidden changed |
| `accepted` | The change is saved |
| `warning` | Nothing happened. Lists warnings to acknowledge before sending again |
| `rejected` | Nothing happened. Gives a reason |

## Commands

- **Circle**: add, remove, rename, move, swap, shuffle, clear
- **Setup**: choose roles, add or remove mutators, assign a role to a seat, deal, set bluffs
- **Seats**: add a traveller, set role, alignment or final vote; mark, unmark or announce a death or return to life
- **Markers**: add, move, remove
- **Phase**: advance, go back
- **Night**: tick or untick a step
- **Votes**: nominate, set voter, close, cancel, set or clear the block
- **Day**: execute, with or without death; exile
- **Timer**: start, pause, extend, stop
- **Reveal**: start with a winner, reveal a seat, reveal the winner, cancel, finish

Circle commands are rejected while a vote is open. The editing switch itself is part of the
browser app, not the saved game.

## Reconnecting

The browser shows a read-only board while disconnected. On reconnecting it receives a full view,
then resends any unconfirmed command with the same ID, which cannot take effect twice.
