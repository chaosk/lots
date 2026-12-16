# Data Model: Storyteller Board

IDs are random UUIDs unless stated. Role, team and night step IDs are text from the files.

## Content

### Rules pack and Script

Formats: [rules-pack.md](contracts/rules-pack.md) and [script.md](contracts/script.md).

| Stored item | Fields | Notes |
|---|---|---|
| Content | hash, kind, JSON | Never changes. Identified by its hash |
| Library entry | id, owner, content hash, name, added at | What the storyteller sees and deletes |

Deleting a library entry leaves the content in place while any game uses it (FR-027).

### Resolved script

The result of combining one pack with one script:

- **Teams**: from the pack.
- **Roles**: the script's definition if complete, otherwise the pack's.
- **Night steps**: first-night and other-night orders, already ordered.
- **Unsupported features**: listed for the storyteller.

## Game

| Field | Type | Notes |
|---|---|---|
| id, owner | ID | The owner is an account |
| parts | account ID to part | Only `storyteller`, held by the owner, in this feature. Feature 003 adds more |
| pack, script | content hash | Fixed for the life of the game |
| seats | ordered list of Seat | The order is the circle, clockwise |
| mutators | list of role IDs | Outside the circle |
| chosen roles | list of role IDs | Repeats allowed, with a warning |
| chosen assignments | seat to role | Only while a mutator allows it |
| bluffs | list of role IDs | The number comes from the game size |
| phase | Phase | |
| nominations | list of Nomination | All days |
| on the block | optional seat | Set only by the storyteller |
| timer | stopped, paused (time left), or running (end time) | Has no effect at zero |
| reveal | optional Reveal | |

### Seat

| Field | Type | Notes |
|---|---|---|
| id | ID | Follows the seat when it moves |
| name | text, 1-40 characters | |
| kind | ordinary or traveller | |
| dealt role | optional role ID | Set by the deal, then fixed |
| current role | optional role ID | Storytellers only |
| alignment | good, evil or not set | Starts as the role's side; not set for travellers |
| life | living or dead | What everyone sees |
| unannounced change | none, death or return to life | Set at night, seen only by storytellers |
| final vote | available or spent | Matters only when dead |
| markers | list of Marker | |

### Marker

`id`, and either a role ID with one of that role's labels, or custom text of 1-100 characters.

### Nomination

`id`, day, nominator, nominee, type (execution or exile), voters, required number, total, state
(open, closed or cancelled) and, once closed, the hint that was shown.

- The type is exile if, and only if, the nominee is a traveller.
- The required number is stored, so later deaths do not rewrite history.
- Final votes are spent when an execution vote closes, not before.

### Reveal

Winning side, revealed seats, and whether the winner has been shown.

## Phases

```text
Setup -> Night 1 -> Day 1 -> Night 2 -> Day 2 -> ...
                 any phase -> Reveal -> Ended
                              Reveal -> back to the same phase (cancel)
```

- Dealing is possible only in Setup. Dealing again replaces the earlier deal.
- Leaving Setup needs a role on every ordinary seat, unless the storyteller overrides it.
- Within 30 seconds of a phase change, the storyteller can go back. The ticked night steps
  and nominations return as they were. Changes made to seats since then are kept.
- A phase cannot change while a vote is open.

## Deaths

| When | Marking a player dead | Selecting an unannounced death |
|---|---|---|
| Night | Sets an unannounced death | Removes it |
| Day | Changes `life` at once | Changes `life` and clears the mark |

- Unannounced changes survive a phase change until announced or removed.
- Vote hints use `life`, never the unannounced change.
- The final vote becomes usable when the death is shown.
- Correcting `life` directly by day is always possible.

## Vote hints

For an execution vote:

1. `counted` = living seats, or all seats, as the pack says. Travellers are included.
2. `required` = the pack's share of `counted`, rounded up, and never below 1.
3. `best` = the highest total today among closed execution votes that reached `required`.
4. The hint is:
   - below `required`: not enough votes
   - equal to `best`: tie, would clear the block
   - above `best`, or no `best`: would be on the block
   - below `best`: not enough to replace the earlier vote

Exile votes use the pack's exile share and report only "enough" or "not enough".

## Warnings

A command that breaks a usual rule is returned with warnings. Sending it again with those
warnings acknowledged carries it out.

| Warning | When |
|---|---|
| Already nominated | The nominator has nominated today, or the nominee has been nominated today. Not for exiles |
| Final vote spent | A dead voter has no vote left. Not for exiles |
| Dead nominator | A dead player nominates. Not for exiles |
| Duplicate role | The chosen roles contain one twice |
| Bluff in play | A chosen bluff is in play or not good |
| Seats without roles | Leaving Setup too early |

Clearing all seats and replacing a game's files also need confirmation, as does shuffling seats after
Setup. The server supplies the random order, as it does for dealing.

## Saved game

One row per game, replaced after every confirmed change. The row and its ID outlast a change of files:
the new game replaces the old one inside it. Feature 003 turns this row into a room.

| Field | Notes |
|---|---|
| game ID, owner | |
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
