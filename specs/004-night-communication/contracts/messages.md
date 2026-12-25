# Contract: Night Messages

Extends [sessions](../../003-remote-sessions/contracts/sessions.md). Views gain the fields in
[data-model.md](../data-model.md).

## Commands

| Who | Command | Contents |
|---|---|---|
| Storyteller | `sendMessage` | `seats` and `blocks` |
| Player | `openMessage` | `message`, a delivery ID |
| Player | `replyToMessage` | `message`, a delivery ID, and `blocks` |

Refusals are `rejected` with a reason to read, as in feature 002.

| Refused | When |
|---|---|
| Not at night | Sending, opening or replying outside the night |
| No such message | An unknown delivery, or one that is not the sender's |
| Nobody there | A chosen seat is empty. Nothing is sent to anyone |
| Not a message | Blocks that break the limits, or name unknown characters or seats |

Messages from a browser may now be up to 64 KB, to fit a board copy.

Ending the night while someone hasn't opened a message returns a warning to the storyteller with their
seats, which can be acknowledged as in feature 002.

## HTTP

| Request | Who | Purpose |
|---|---|---|
| `GET /api/sessions/{id}/messages` | storytellers, spectators with board access | Earlier nights of this game |

## Presets in a rules pack or character

`messages` is an optional list. An example with invented text:

```json
{
  "messages": [
    { "id": "spare-jobs", "name": "Spare jobs", "color": "#1f5f8f", "picture": "nobody",
      "blocks": [{ "text": "Nobody aboard has these jobs" }, { "characters": "bluffs" }] },
    { "id": "pick-two", "name": "Pick two", "blocks": [{ "text": "Point out two people" }] }
  ]
}
```

| Block | Fixed value | Filled in from the board |
|---|---|---|
| `text` | Text | - |
| `side` | `good`, `evil` | `recipient` |
| `yesNo` | `yes`, `no` | - |
| `acknowledgement` | `true` | - |
| `number` | A number | - |
| `characters` | List of character IDs | `bluffs`, `recipient` |
| `players` | - | `good`, `evil`, or `{ "characterType": "…" }` with a character type's ID, or `{ "team": "…" }` in a script's own characters |

- `color` and `picture` are optional. The picture is one of `spark`, `fork`, `nobody`, `horns`, `pair`, `face`,
  `eye` and `target`, which LOTS draws itself. The player sees both on the first text of the message. A character's
  preset without a color has its character type's.
- A preset's text is sent as a phrase, which only storytellers can send.
- `null` asks for the value when the preset is pressed: a player on the circle, a character from a grid, or text. For
  a side, yes or no, and a number, the buttons that fit are pointed out.
- Each player and character becomes a block of its own, so that it can be taken out alone.
- `recipient` asks, like `null`, when several players are chosen.
- `players` leaves out the recipient, if there is only one.
- A pack without `messages` gets general ones, which use the names and colors of its evil character types.
- IDs must be unique within the pack or character, and characters must exist. Mistakes refuse the file, as in
  feature 002. At most 50 presets per pack and 10 per character, with at most 12 blocks each.
