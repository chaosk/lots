# Data Model: Storyteller Board

IDs are random UUIDs unless stated. Character, character type and night step IDs are text from the files.

## Content

### Rules pack and Script

Formats: [rules-pack.md](contracts/rules-pack.md) and [script.md](contracts/script.md).

| Stored item | Fields | Notes |
|---|---|---|
| Content | hash, kind, JSON | Never changes. Identified by its hash |
| Library entry | id, owner, content hash, name, added at | What the storyteller sees and deletes |
| Last choice | owner, pack entry, script entry | One per account. Set whenever its owner chooses files in a session, and forgotten when either entry is deleted |

Deleting a library entry leaves the content in place while any session uses it (FR-027).

### Resolved script

The result of combining one pack with one script:

- **Character types**: from the pack.
- **Characters**: the script's definition if complete, otherwise the pack's.
- **Pair rules**: two character IDs and a text. The script's, then the pack's for pairs the script has no rule for.
  Only pairs with both characters on the script.
- **Night steps**: first-night and other-night orders, already ordered.
- **Unsupported features**: listed for the storyteller.

## Session

A session holds one game at a time and outlasts it.

| Field | Type | Notes |
|---|---|---|
| id | ID | Never shown. Open boards and, later, people in the session belong to it |
| code | text, 4-40 characters | The address. Small letters, digits and single hyphens. Unique among sessions |
| owner | account ID | At most 3 sessions each |
| pack, script | optional content hash | Both or neither. From the owner's last choice, if there is one |
| script name | optional text | For the list of sessions |
| game | Game | There from the start. Without files, only the circle and the timer work |

Codes are tidied before they are used or looked up: capitals become small letters, runs of spaces and
hyphens become one hyphen, and hyphens at either end go.

Choosing other files keeps the session and puts a new game in it. Each seat keeps its ID, name and
place, and loses everything else. Travellers become ordinary seats. If that changes anything else,
it needs confirmation.

## Game

| Field | Type | Notes |
|---|---|---|
| parts | account ID to part | Only `storyteller`, held by the owner, in this feature. Feature 003 adds more |
| seats | ordered list of Seat | The order is the circle, clockwise |
| mutators | list of character IDs | Outside the circle |
| chosen characters | list of character IDs | Repeats only where the content allows them |
| chosen assignments | seat to character | Only while a mutator allows it |
| bluffs | list of character IDs | The number comes from the game size |
| phase | Phase | |
| since | time, optional | When this night or day began. Going back returns the earlier time |
| nominations | list of Nomination | All days |
| timer | stopped, paused (time left), or running (end time) | Has no effect at zero |
| reveal | optional Reveal | |

### Seat

| Field | Type | Notes |
|---|---|---|
| id | ID | Follows the seat when it moves |
| name | text, 1-40 characters | |
| kind | ordinary or traveller | Traveller if, and only if, the current character is a traveller's. Can't change during a vote |
| dealt character | optional character ID | Set when characters are assigned, then fixed until they are assigned again. Never a traveller's |
| current character | optional character ID | Storytellers only |
| alignment | good, evil or not set | Starts as the character's side. Not set when a seat becomes a traveller's, and the new character's side when it stops being one |
| life | living or dead | What everyone sees |
| unannounced change | none, death or return to life | Set at night, seen only by storytellers |
| final vote | available or spent | Matters only when dead |
| reminder tokens | list of Reminder token | |

### Reminder token

`id`, and either a character ID with one of that character's labels, or custom text of 1-100 characters.

### Nomination

`id`, day, time, nominator, nominee, type (execution or exile), voters, required number and state
(open, closed or cancelled). The total is the number of voters.

- The type is exile if, and only if, the nominee is a traveller.
- The required number is stored, so later deaths do not rewrite history.
- Final votes are spent when an execution vote closes, not before. Only packs in which the dead vote once have them.

### Reveal

Winning side, revealed seats, and whether the winner has been shown.

## Phases

```text
Setup -> Night 1 -> Day 1 -> Night 2 -> Day 2 -> ...
                 any phase -> Reveal -> Ended
                              Reveal -> back to the same phase (cancel)
```

- Characters are assigned only in Setup. Assigning again replaces the earlier characters. The code calls this `Deal`.
- Leaving Setup needs a character on every ordinary seat, unless the storyteller overrides it.
- Within 30 seconds of a phase change, the storyteller can go back. The nominations
  return as they were. Changes made to seats since then are kept.
- A phase cannot change while a vote is open.

## Deaths

| When | Marking a player dead | Selecting an unannounced death |
|---|---|---|
| Night | Sets an unannounced death | Removes it |
| Day | Changes `life` at once | Changes `life` and clears the mark |

- Unannounced changes survive a phase change until announced or removed.
- The votes needed use `life`, never the unannounced change.
- The final vote becomes usable when the death is shown.
- Correcting `life` directly by day is always possible.

## Votes needed

1. `counted` = living seats, or all seats, as the pack says. Travellers are included.
2. `required` = the pack's share of `counted`, rounded up, and never below 1.

3. Once an execution vote today has reached that, a later one needs more than the highest. If the pack's `ties`
   is `nobody`, as many are shown as a tie, until there has been one. If it is `last`, as many are enough.

A vote with at least that many is marked in the vote history. Nothing follows from it by itself.

## Warnings

A command that breaks a usual rule is returned with warnings. Sending it again with those
warnings acknowledged carries it out.

| Warning | When |
|---|---|
| Already nominated | The nominator has nominated today, or the nominee has been nominated today, as often as the pack allows: once, unless it says otherwise. Not for exiles |
| Final vote spent | A dead voter has no vote left. Not for exiles |
| Dead nominator | A dead player nominates. Not for exiles |
| Duplicate character | Assigning a character more than once after what allowed that is gone |
| Bluff in play | A chosen bluff is in play or not good |
| Seats without characters | Leaving Setup too early |

Clearing all seats and replacing the files of a game that has begun to be set up also need confirmation, as does shuffling seats after
Setup. The server supplies the random order, as it does for assigning characters.

## Saved session

One row per session, replaced after every confirmed change.

| Field | Notes |
|---|---|
| the session's own fields | See [Session](#session) |
| created at | |
| version | Goes up by one with each change. A save with an outdated version is refused |
| format version | Lets later releases read older games |
| state | The whole game, as JSON |
| recent command IDs | The last 200, so a repeated command has no second effect |
| storyteller gone since | Set when the last connected storyteller disconnects and cleared when one returns. On starting, the server fills it in only where it is empty. The row is deleted 15 minutes after this time, but never within a minute of the server starting (FR-044) |

**Rules checked by tests**

- Every command from someone without the storyteller part is refused and changes nothing.
- Saving and reopening a game at any point gives the same game.
- A rejected command, or one with unacknowledged warnings, changes nothing.
- Sending the same command ID twice has one effect.
- Moving, swapping or shuffling seats never changes what is attached to them.
