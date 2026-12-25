# Research: Traits

No open questions remain from the spec. These are the design decisions, taken after reading the 002 to 006 code.

## One shape for traits

- **Decision**: `core/src/content/traits.rs` defines `enum Trait` with a variant per entry and its options, and `Time`. Reading an entry, checking its options against the pack and the character, and reporting problems all happen there. `Character` gets `traits: Vec<Trait>`. Today's fields (`chooses_assignments`, `gives_bluffs`, `never_dealt`, `repeats`, `lets_repeat`, `replaces_with`, `sees_board`) become methods that ask the list, so callers don't change.
- **Rationale**: FR-002. A new trait is a variant, its reading, and the code where it acts, nothing else.
- **Alternatives considered**: keeping one field per feature, which grows `Character` and `character.rs` with every trait; a trait object per entry, which is more machinery than an enum needs.

## When a trait counts

- **Decision**: `core/src/game/traits.rs` answers, from the game and content: which characters are on the script, in play as a mutator, or dealt to someone; whether a seat's character has its ability (no face-up `noAbility` token on it); which face-up tokens of a character lie on a seat; and a seat's counted-as character type (`replace-type`).
- **Rationale**: every new trait needs some of these, and they must agree between votes, views and messages.

## `time`

- **Decision**: `Time` has `pregame` (before the first night), `day` and `night`, the values the script format uses. Unknown values are reported, and the action is never offered. No `time` means any time.
- **Rationale**: FR-004 and the spec's edge case.

## Secret votes

- **Decision**: `Nomination.secret`, set when the vote starts. In views for players and spectators without board access, a secret vote has no voters and no count, `hands` shows only the viewer's own, and the "?" comes from the viewer's own vote. Storytellers get everything. Vote sounds are played by the board from what it receives, so they follow.
- **Rationale**: FR-011 to FR-013. Filtering where the view is built means nothing reaches the browser (Principle II).
- **Alternatives considered**: sending everything and hiding it in the board. Ruled out by Principle II.

## Weighted votes

- **Decision**: a vote counts the sum of each voter's weight. A weight is `hands × product of multipliers`, with hands 1 except for extra hands. Weights are fixed for each seat when the pointer passes it and kept in `Nomination.weights`, so the history doesn't change when tokens move later. `total()` sums them, and `count_at` adds them up to a place.
- **Rationale**: FR-020, FR-021, FR-081, and the edge case "hands first, then multiplied".

## Extra hands

- **Decision**: `RaiseHand` gets an optional number of hands, accepted from a dead player only while their own notes have a face-up token of a character with `extra-hands` on their seat, up to `value`. Whether the hands count and whether the final vote is spent is worked out when the pointer passes, from the storyteller's tokens, and kept in `Nomination.free` for seats whose final vote isn't spent.
- **Rationale**: FR-080 to FR-082. The choice on the player's screen depends only on their notes.

## Dead-only votes

- **Decision**: when an execution vote starts, if a `dead-only` character is dealt to a living player with their ability, the vote is marked `only_dead`. Then only dead players and that player may raise a hand, nobody's final vote is spent, and the aim is `None`, shown as "No majority is needed".
- **Rationale**: FR-100. Fixing it at the start keeps the vote stable if tokens change during it.

## Pointing votes

- **Decision**: `Game.pointing: Option<PointingVote>`, with the character, who takes part (fixed at the start from the counted-as character types), arrows, and when the countdown ends. Commands `StartPointing`, `Point`, `FreezePointing`, `EndPointing`. Player views get it only if they take part; storytellers always. It can't start while a vote is open, nor a vote while it runs.
- **Rationale**: FR-030 to FR-035. One at a time keeps the circle readable.

## Public reminder tokens

- **Decision**: `PublicSeat.reminders` holds the face-up and upside-down tokens of characters with `reminder` / `public`, in the order they lie.
- **Rationale**: FR-040, FR-041. Others' tokens are left out entirely, so their number doesn't show.

## Counted as another character type

- **Decision**: `Preset::fill` and pointing participation ask `traits::type_of_seat`, which returns the `replace-type` character type of the last such face-up token on the seat, or the seat's character's character type. Side lists keep using the seat's alignment, which the storyteller sets.
- **Rationale**: FR-070.

## Waking at another's step

- **Decision**: `game/traits.rs` lists extra night steps: for each face-up `takes-turn` token whose text matches, and whose `when` is met, the token's character at the step of the seat's character. The board's night order inserts them after that step.
- **Rationale**: FR-090. It is only on the storytellers' board, which players don't receive.

## Final votes back and characters again

- **Decision**: `GiveFinalVotesBack` sets `final_vote_spent` to false for every dead seat. `SendCharactersAgain` writes each sitting player's current character and alignment onto their own screen, as `Session::hand_out` does with the dealt one, so it lives in `core/src/session`. Both are refused unless the mutator with the trait is in play and its `time` allows it.
- **Rationale**: FR-050, FR-060.
