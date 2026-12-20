# Data Model: Remote Sessions

Extends the [board's data model](../002-storyteller-board/data-model.md). IDs are random.

## Session

The saved game row from feature 002, with these additions. It is deleted 15
minutes after the last storyteller disconnects (`storyteller gone since` in feature 002).

| Field | Type | Where | Notes |
|---|---|---|---|
| id, owner | ID | column | The owner is always a storyteller, except when blocked |
| code | unique | column | From feature 002. Storytellers can change it, which ends the old one |
| people | list of Person | state | |
| removed | list of account IDs | state | Cannot enter until let back in |
| screens | list of Player's screen | state | |
| reached | list of seat IDs | state | Seats whose character was sent to whoever sat there, since characters were last assigned |
| number | from 1 | state | Counts the games played in this session |
| board access | account ID to asked or granted | state | For spectators. Cleared when a new game starts |
| invitations | list of account IDs | state | Invited to be storytellers, not yet accepted |
| game | Game | state | As in feature 002, with a live vote |

Limits: 3 sessions per owner, 20 seats, 50 spectators, 5 connections per person in a session.

### Person

| Field | Notes |
|---|---|
| account ID | |
| part | Storyteller, player of a seat, or spectator. Always exactly one |
| since | Decides who becomes owner: the storyteller who has been one the longest |

Display names and pronouns come from the account. Connected or away, and since when, is kept in memory only.

### Moving between parts

```text
(code) -> spectator <-> player          sit, leave, freed, seat removed, seat taken over
          spectator  -> storyteller     accepts an invitation
          player     -> storyteller     accepts an invitation; leaves the seat
          storyteller -> spectator      steps down; refused for the last one
any part -> out                         removed, blocked, account deleted
```

Someone removed goes on the removed list. Closing the page is leaving: the person keeps their part, and
a player keeps their seat for 3 minutes.

### Seat additions

| Field | Notes |
|---|---|
| occupant | Optional account ID. At most one seat per person |

Sitting down sets the seat's name to the person's display name. Storytellers can rename it. The person's
pronouns stay theirs: everyone sees them with the seat for as long as they sit there.

A seat can be taken when it has no occupant, or when its occupant has been away for 3 minutes.

### Player's screen

Belongs to one person in one seat.

| Field | Notes |
|---|---|
| account ID, seat ID | |
| own character, own alignment | What the player was sent or has set |
| notes | For each other seat: suspected character, suspected alignment and reminder tokens |
| bluffs | Character IDs that the player wrote down, at most as many as the game size has. Empty at first |

- Created blank when someone sits down, unless theirs for that seat still exists.
- Assigning characters writes each one, with its side, to the screen of every occupied ordinary seat.
  Sending does the same for seats that were empty then, with the character first assigned. Nothing else copies from the board to a screen.
- When a seat becomes a traveller's, its player's own character and alignment are cleared. The public
  traveller token takes their place.
- Deleted when someone else sits there, the seat is removed, the person's account is deleted or a
  new game starts.
- Notes about a seat are removed with that seat.
- At most 20 reminder tokens per seat and 100 characters per custom reminder token.

## Live vote

Part of an open nomination.

| Field | Notes |
|---|---|
| order | Seat IDs, starting clockwise of the nominee and ending with the nominee. Fixed at the start |
| countdown | 3 seconds or none |
| time per seat | 0.5 to 3 seconds. Default 0.7 |
| running since, or paused at | Gives the pointer's position at any time |
| hands | Seat ID to raised or lowered. All start lowered |
| locked up to | How many seats in the order are locked |

```text
waiting -> countdown -> moving <-> paused
              any of these -> waiting (restart)
              any of these -> cancelled
                           moving -> closed (last seat locked)
```

- Each lock is saved. Reopening a session puts a running vote back as paused at the first unlocked seat.
- A dead player without a final vote cannot raise a hand, except in an exile vote.
- A storyteller's correction applies before or after the lock.
- Closing works as in feature 002: it fixes the votes and spends final votes.
- If a seat's person changes before its lock, the hand is lowered.

Vote speed and countdown are saved with each account as personal settings.

## Message

`id`, session ID, account ID of the writer, channel, account ID of the other person, text (1-500
characters), sent at. Deleted with the session or the account of either person, and when a new game
starts.

| Channel | Other person | Who receives it |
|---|---|---|
| `everyone` | - | everyone in the session |
| `spectators` | - | spectators and storytellers |
| `to_player` | the player | that player and the storyteller who wrote it |
| `to_storyteller` | the storyteller | that storyteller and the player who wrote it |
| `between_storytellers` | the other storyteller | those two storytellers |
| `direct` | the player written to | those two players and all storytellers |

Earlier, all storytellers shared one `storytellers` conversation with each player and
one `tellers` among themselves. The migration gives a player's message to the storytellers to whoever
answered it last, or else to the session's owner, and copies a storytellers' message to each of the
others.

Everyone but storytellers is sent only messages from the last 5 minutes, and their browsers remove
each one as it reaches that age. What someone receives follows from their part now, so someone who
sits down no longer receives the spectators' messages.

## Session member

Session ID, account ID and part. Written in the same transaction as the session. Used to list a
person's sessions and to find sessions affected when an account is blocked or deleted.

## Views

| View | Contents |
|---|---|
| Public | Seats with name, occupant, connected or away, life, final vote, and character if a traveller; mutators; phase; timer; nominations with voters and totals; live vote; number of spectators; revealed characters and winner |
| Spectator | Public |
| Player | Public, plus their own screen |
| Board, read only | The board without invitations, for a spectator with access |
| Board | Public, plus all of feature 002's board, people by name, requests for board access and invitations |

- The public view says whether the reveal is open, and only what has been revealed.
- A nomination's required number is public.
- An unannounced death is only on the board.
- Whether characters have been assigned is only on the board.

**Rules checked by tests**

- Two sessions that differ only in hidden state give everyone without access to the board the same view.
- Each command, tried by each part, does what "Who can do what" in the spec says. A refusal changes
  nothing.
- A deleted session leaves nothing behind, and its code looks like a wrong one.
- A spectator is never sent a message older than 5 minutes.
- A session with a storyteller never ends up without one, except by removal of an account.
- No one ever has two parts or two seats.
- Saving and reopening during a vote keeps every confirmed choice.
