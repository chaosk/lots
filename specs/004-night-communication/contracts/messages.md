# Contract: Night Messages

Extends [sessions](../../003-remote-sessions/contracts/sessions.md). Views gain the fields in
[data-model.md](../data-model.md).

## Commands

| Who | Command | Contents |
|---|---|---|
| Storyteller | `sendMessage` | Seats and blocks |
| Player | `openMessage` | Delivery ID |
| Player | `replyToMessage` | Delivery ID and blocks |

| Refusal | When |
|---|---|
| `not_night` | Sending, opening or replying outside the night |
| `no_such_message` | An unknown delivery, or one that is not the sender's |
| `nobody_there` | A chosen seat is empty. Nothing is sent to anyone |
| `invalid_message` | Blocks that break the limits, or name unknown characters or seats |

A storyteller's messages may be up to 64 KB, to fit a board copy. Others stay at 16 KB.

Ending the night with unopened or unanswered messages returns a warning to the storyteller, who can
acknowledge it as in feature 002.

## HTTP

| Request | Who | Purpose |
|---|---|---|
| `GET /api/sessions/{id}/messages` | storytellers, spectators with board access | Earlier nights of this game |

## Presets in a rules pack or character

`messages` is an optional list. An example with invented text:

```json
{
  "messages": [
    { "id": "spare-jobs", "name": "Spare jobs",
      "blocks": [{ "phrase": "Nobody aboard has these jobs" }, { "characters": "bluffs" }] },
    { "id": "pick-two", "name": "Pick two", "blocks": [{ "phrase": "Point out two people" }] }
  ]
}
```

| Block | Fixed value | Filled in from the board |
|---|---|---|
| `phrase`, `text` | Text | - |
| `side` | `good`, `evil` | `recipient` |
| `yesNo` | `yes`, `no` | - |
| `acknowledgement` | `true` | - |
| `number` | A number | - |
| `characters` | List of character IDs | `bluffs`, `recipient` |
| `players` | - | `good`, `evil` |

- `null` gives an empty block for the storyteller to fill in.
- `recipient` stays empty when several players are chosen.
- Empty blocks must be filled in or removed before sending.
- IDs must be unique within the pack or character, and characters must exist. Mistakes refuse the file, as in
  feature 002. At most 50 presets per pack and 10 per character.
