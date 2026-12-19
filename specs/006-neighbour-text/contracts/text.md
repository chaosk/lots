# Contract changes: Neighbour text

Changes to the WebSocket of [003](../../003-remote-sessions/contracts/sessions.md). Everything else stays.

## Browser to server

A message with `to` of type `player` from a player is accepted only if `person` is beside them now. Otherwise the answer is `rejected`, to the sender only, with the reason "You can write only to the players beside you." It is not kept, and nobody gets a `chat` or a `passed` for it.

Messages to `player` from a storyteller, and to `everyone` or `storytellers`, are unchanged.

## Server to browser

In a `player` view, each of `fellows` gains `beside`:

```json
{ "seat": "…", "person": "…", "beside": true }
```

`beside` is true for the player's neighbours: the nearest seat with someone in it on each side of the circle, dead or alive. The view is sent again after every change to the seats.
