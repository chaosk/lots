# Contract: live commands and views

These are added to the commands and views of 003 (`core/src/command.rs`, `core/src/view`). Every command is refused with a reason when its trait isn't available, at the wrong time, or from the wrong person.

## Storyteller commands

| Command | Allowed when | Effect |
|---|---|---|
| `SetSecret { nomination, secret }` | a `hidden` character is on the script, and the pointer hasn't started | Marks the vote secret, or not |
| `GiveFinalVotesBack { mutator }` | that mutator has `ghost-votes`, is in play, and `time` allows | Every dead seat gets its final vote back |
| `SendCharactersAgain { mutator }` | that mutator has `distribute-roles`, is in play, and `time` allows | Each sitting player's own screen shows their current character and alignment |
| `StartPointing { character }` | the character has `pointing`, is in play, `time` allows, and no vote or pointing vote is open | Opens a pointing vote. Who takes part is fixed now |
| `FreezePointing` | a pointing vote is open and not frozen | Starts the 3-2-1 countdown. Then arrows are fixed |
| `EndPointing` | a pointing vote is open | Removes it. A frozen result stays in the history of the day |

## Player commands

| Command | Allowed when | Effect |
|---|---|---|
| `RaiseHand { raised, hands }` | `hands` is new and optional. More than 1 only from a dead player whose own notes have a face-up token of an `extra-hands` character on their seat, up to its `value` | As today. `hands` is kept until the pointer passes |
| `Point { at: Option<seat> }` | the player takes part in an open pointing vote that isn't frozen | Sets, changes or takes back their arrow |

## Views

**Storytellers, and spectators with board access**, see everything, including:

- `Nomination.secret`, `weights`, `free`, `only_dead` and `hands`;
- the pointing vote;
- every reminder token;
- extra night steps.

**Players, and spectators without board access**:

- A vote has `secret`, `aim` and `only_dead`. In a secret vote:
  - `voters` holds only the viewer's own hand, if they raised it;
  - there are no counts, weights, `hands`, `free` or pointer counts;
  - `Public.hands` holds only their own hand.
  The same holds in the history and after the final reveal.
- `Game.pointing` is present only for those taking part, with every arrow. Others don't receive the field at all.
- `PublicSeat.reminders` holds only tokens of characters with `reminder` / `public`.
- A player's own screen includes `extra_hands: Option<u8>`, worked out from their own notes only.

Updates caused only by hidden changes, such as a hand in a secret vote, are not sent to those who can't see them (FR-005).
