# Research: Neighbour text

There were no open questions. These are the decisions taken while reading the 003 code.

## Where the rule lives

- **Decision**: `Session::neighbours(who)` in `core/src/session/people.rs`, next to `fellows`.
- **Rationale**: Principle VI puts rules in the core. The server's `Channel::of` already asks the core for `fellows`, so it can ask for neighbours the same way.
- **Alternatives considered**: working it out in the browser from the circle. Rejected, because the server and the board could then disagree.

## How the board learns who is beside

- **Decision**: `Fellow` gets `beside: bool`. The player's view already lists every fellow.
- **Rationale**: Voice needs every fellow (005 private chats with anyone), text needs only those beside. One list with a flag keeps both, and it changes with every seat change, because the view is sent again then.
- **Alternatives considered**: a second list of neighbours. It would repeat the seats and names. Shrinking `fellows` to neighbours would have taken the voice button away from everyone else.

## Empty seats, dead players and small circles

- **Decision**: go around the circle from the player's seat in each direction, skip seats nobody sits in, and stop at the first occupied one. Dead players count. With two players, the other one is beside on both sides and is listed once. Alone, there is nobody.
- **Rationale**: the spec (FR-002 and the edge cases).

## A message to someone who is no longer beside

- **Decision**: the server checks neighbours when it handles the message, and answers "You can write only to the players beside you." The message is not kept, and nothing passes.
- **Rationale**: FR-003. It is the same path as any other refused message in 003, which tells only the writer.

## Conversations with earlier neighbours

- **Decision**: the conversation stays in the text tray until its messages disappear (003 FR-057). Where one writes, it shows "You can write only to the players beside you." instead.
- **Rationale**: FR-006. The messages belong to the conversation, not to the seats.
