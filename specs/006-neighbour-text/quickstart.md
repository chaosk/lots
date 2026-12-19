# Quickstart: Neighbour text

## Prerequisites

As in [005](../005-voice-and-video/quickstart.md): `docker compose up -d --wait`, then `cargo leptos watch`. Voice isn't needed.

## Automated

- `cargo test -p lots-core --test neighbours`: neighbours in circles with empty seats, dead players, two players and one.
- `COMPOSE_PROJECT_NAME=lots cargo test --test chat`: a message to someone who isn't beside is refused, nobody receives it or sees it pass, and a swap changes who can be written to.
- `cd e2e && npx playwright test tests/text.spec.ts`: the buttons after [Enter] and the note in an earlier neighbour's conversation.

## By hand

1. Seat five people. As the third, press [Enter]. The envelope shows on the second and fourth seats and on the storyteller. The voice button shows on every player.
2. Write to the fourth. Everyone sees the message pass between the third and fourth seats.
3. As the storyteller, swap the fourth seat with the first. The third player's envelope moves to the new fourth person. The conversation with the earlier neighbour stays, and says "You can write only to the players beside you." where one writes.
4. Kill the second player. They are still beside the third, who can still write to them.
5. Let the second player leave their seat. The first player is now beside the third.
