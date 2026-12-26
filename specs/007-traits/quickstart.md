# Quickstart: Traits

## Prerequisites

The local setup from the README: `docker compose up -d`, then `cargo leptos watch`. Use a script from the example pack with characters that have the entries in [contracts/script.md](./contracts/script.md). The tests bring their own script.

## Automatic checks

```sh
cargo test -p lots-core --test 'traits_*'       # rules first
COMPOSE_PROJECT_NAME=lots cargo test --test traits   # what each viewer receives
cd e2e && npx playwright test traits            # the board
sh scripts/check                                # everything
```

## By hand

Use one storyteller and three players in separate browsers.

1. **Secret vote**: with a `hidden` character on the script, nominate and switch on "Secret vote".
   - Players see "Majority is X" and their own grey hand.
   - Once they vote, they see "?" on their token.
   - The storyteller sees every grey hand and the count, and hears the sounds. Players hear nothing.
2. **Multiplier**: put a ×3 token on a seat. When that player votes after two others, the count goes from 2 to 5.
3. **Extra hands**: a dead player sets the token in their notes and raises 2 hands.
   - Without the storyteller's token, it counts 1 and spends the final vote.
   - With it, it counts 2 and the final vote is kept.
4. **Dead-only**: with that character dealt to a living player, only the dead and that player can raise a hand, and the vote says no majority is needed. With a `noAbility` token on that seat, it's an ordinary vote.
5. **Final votes back**: from the mutator's popover, by day, every dead player has their final vote again.
6. **Pointing**: start it from the character's popover.
   - The players of the `global` character type see each other's arrows, and the most-pointed-at player in the middle.
   - The others see nothing.
   - The 3-2-1 countdown freezes it.
7. **Public tokens**: a public token on a seat appears for everyone, with its words and picture. Other tokens don't appear.
8. **Counted as another character type**: a `replace-type` token on a seat takes that player out of the character type's automatic message list and out of the pointing vote, and puts them in the named character type.
9. **Night order**: a `takes-turn` token puts its character into the night order at the step of the seat's character, and only while the `when` token lies on the holder's seat, if there is one.
10. **Characters again**: "Send everyone their character" changes each player's own screen to their current character.

See [data-model.md](./data-model.md) for who receives what.
