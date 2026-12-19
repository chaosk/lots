# Data model: Neighbour text

Nothing new is stored.

## Neighbour (worked out, not stored)

For a seated player: the nearest seat with someone in it, going around the circle from theirs in each direction.

- Seats nobody sits in are skipped. Dead players are not.
- The circle has no ends: after the last seat comes the first.
- Each person appears once, so with two players there is one neighbour.
- A player alone has none. Storytellers and spectators have none.

## Fellow (in the player's view, changed)

| Field | Meaning |
|---|---|
| `seat` | Their seat, as before |
| `person` | Who sits there, as before |
| `beside` | New. Whether they are this player's neighbour, so that text can go to them |

The view is sent again after every change to the seats, so `beside` follows them.
