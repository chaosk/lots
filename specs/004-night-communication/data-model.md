# Data Model: Night Communication

Extends the [session](../003-remote-sessions/data-model.md). IDs are random.

## Message

| Field | Notes |
|---|---|
| id | Seen only on the board |
| night | Its number |
| sender | Account ID and display name at the time |
| blocks | 1 to 12 |
| sent at | |
| deliveries | One for each recipient |

### Delivery

| Field | Notes |
|---|---|
| id | The only ID its recipient sees |
| account ID, seat ID, name | Who received it, and where they sat |
| opened at | Optional. The first time only |
| replies | In order, at most 20. Each has 1 to 12 blocks and a time |

### Blocks

| Block | Value | In a message | In a reply |
|---|---|---|---|
| Phrase | Text from a preset | Yes | No |
| Side | Good or evil | Yes | No |
| Yes or no | Yes or no | Yes | Yes |
| Acknowledgement | None | Yes | Yes |
| Number | 0 to 99 | Yes | No |
| Players | 1 to 20 seats, with their names at the time | Yes | Yes |
| Characters | 1 to 20 characters on the script | Yes | Yes |
| Text | 1 to 500 characters | Yes | Yes |
| Board copy | See below | At most one | No |

### Board copy

A list of seats in circle order. Each has a name and, if shown, a character, side, living or dead, final
vote and markers. Mutators are listed if shown. It has no IDs from the board. A part left out is simply
absent, and the player sees a plain seat.

## Life of a message

```text
sent -> opened -> replied (any number of times)
night ends: gone from the recipient's view, no more replies
next night begins: moved to the history
new game, or session deleted: deleted
```

- Sending is possible only in a night phase, to seats with a person in them.
- A delivery belongs to its account. It is in that person's view only while it is the same night and
  they are in the seat where they received it.
- If the storyteller goes back to the night, its messages return to their recipients' views.
- When an account is deleted, its name and text in the current state and history are removed.

## History

A table of session ID, game number, night, and message with its deliveries as JSON. Written only when the
next night begins or the game ends, and never changed except when an account is deleted.

## Views

| View | Addition |
|---|---|
| Player | This night's deliveries to them: ID, blocks, whether opened, own replies |
| Board, and read only | This night's messages with every delivery |
| Spectator | Nothing |

**Rules checked by tests**

- Two sessions that differ only in messages to one person give everyone else without board access the same
  view.
- Nothing in a delivery differs between a message sent to one person and to several.
- No command about messages changes the game, a screen or the night order.
- A board copy with something removed equals a copy of a board that never had it.
- Opening or replying through someone else's delivery ID is refused like an unknown ID.
