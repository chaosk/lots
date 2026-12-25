---
description: "Tasks for 007 traits"
---

# Tasks: Traits

**Input**: `specs/007-traits/` (plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md)

**Tests**: Required.
- Core tests come first and must fail before the code is written (Principle VI).
- Server tests check what each kind of viewer receives (Principle II, FR-005).
- Playwright tests cover the board.

**Content**: Tests use only our own characters, character types and token words, such as the pickers and crows in `core/tests/support/mod.rs` or the example pack. No third-party names anywhere (Principle I).

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Add test characters with every new entry to `core/tests/support/mod.rs` `content()`. Use our own words.
  - `hidden`
  - `multiplier` with values -1, 2 and 3
  - `extra-hands` with value 2
  - `dead-only`
  - `ghost-votes` with time `day`, on a mutator
  - `pointing` with time `day` and global `crow`
  - `pointing` without `global`
  - `public`
  - `replace-type` with value `picker`
  - `takes-turn` with and without `when`
  - `distribute-roles`, on a mutator
  - `noAbility` on the pack
- [X] T002 [P] (So far: the Bellringer's secret votes, and `noAbility`.) Add the same kinds of entries to the example pack `content/example/lighthouse.pack.json`, on our own characters, so the board can be tried by hand. Keep the characters that exist and their wording.

## Phase 2: Foundational

These block every story.

- [X] T003 Write failing tests in `core/tests/traits.rs` for in play, having an ability, and the counted-as character type. Cover:
  - which characters are on the script, in play as a mutator, or dealt to someone;
  - a seat's face-up tokens of a character, upside-down tokens counting as absent;
  - a seat's character has an ability unless one of its face-up tokens has a `noAbility` text;
  - the counted-as character type.
- [X] T004 Create `core/src/game/traits.rs` with the helpers these tests need, exported from `core/src/game/mod.rs`.

## Phase 3: User Story 7, one shape for all traits (P1)

Blocks every other story.

**Goal**: every `special` entry is read once into a `Trait`. The seven features of 002 to 004 keep working.

**Independent test**: import the owner-style test script. The report lists only unknown entries, `open-eyes` included, plus problems with options. All earlier tests pass unchanged.

- [X] T005 [US7] Write failing tests in `core/tests/content.rs`:
  - every entry in [contracts/script.md](./contracts/script.md) is read with its options;
  - `open-eyes` and other unknown entries are reported as not supported;
  - an unknown `time`, an unknown character type in `global` or `replace-type`, a missing or out-of-range `value`, and a `takes-turn` token the character doesn't have are each reported once and change nothing;
  - `noAbility` is read from the pack.
- [X] T006 [US7] Create `core/src/content/traits.rs` with `Trait` and `Time` as in data-model.md "Trait", the reading of an entry, and the problem reports. Export it from `core/src/content/mod.rs`.
- [X] T007 [US7] In `core/src/content/character.rs`:
  - replace the bool fields with `traits: Vec<Trait>`;
  - add methods with the old names (`chooses_assignments`, `gives_bluffs`, `never_dealt`, `repeats`, `lets_repeat`, `replaces_with`, `sees_board`) so callers keep compiling;
  - send unknown entries to `Unsupported::Special` as before;
  - add the new problem kinds to the import report.
- [X] T008 [US7] Read `noAbility` into `Content.no_ability` (data-model.md "Content.no_ability") in `core/src/content/pack.rs` and `core/src/content/mod.rs`.
- [X] T009 [US7] Run all core, server and board tests that touch 002 to 004 features (`cargo test --workspace`). Fix anything the change broke without changing the tests' expectations.

## Phase 4: User Story 1, secret votes (P1) 🎯 MVP

**Goal**: storytellers mark a vote secret. Players see only their own grey hand and "?" once they vote. Everyone sees "Majority is X".

**Independent test**: in a secret vote, a player's and a spectator's views have no other hands and no count, both live and in the history. The storyteller's view has everything.

- [X] T010 [P] [US1] Write failing core tests in `core/tests/traits_votes.rs`:
  - `SetSecret` is refused without a `hidden` character on the script, and after the pointer has started;
  - while the vote runs and after it closes, the player's and spectator's views (`see`, `public`) hold only their own hand, with no counts;
  - spectators with board access, and storytellers, see everything.
- [X] T011 [P] [US1] Write a failing server test in `tests/traits.rs`. Over the live connection, a player and a spectator without board access never receive another hand or the count of a secret vote. Hands raised by others send them no update at all (FR-005).
- [X] T012 [US1] Add `Nomination.secret` (data-model.md "Nomination.secret") and the `SetSecret` command (contracts/live.md) in `core/src/game/mod.rs`, `core/src/game/live_vote.rs` and `core/src/command.rs`.
- [X] T013 [US1] Filter secret votes for players and spectators without board access in `core/src/view/public.rs` and `core/src/view/mod.rs`:
  - in `votes`, their own hand only;
  - in `hands`, their own only;
  - no counts in the pointer.
  The history and the final reveal follow the same rule.
- [X] T014 [US1] Don't send updates caused only by hidden hands to those who can't see them, in `src/sessions/` where views are compared before sending.
- [X] T015 [US1] Board, in `app/src/board/day.rs`, `app/src/board/pointer.rs` and `app/src/board/sounds.rs`:
  - a "Secret vote" switch on the nomination, shown only when the script has a `hidden` character;
  - grey hands for the storyteller and for the voter's own hand;
  - "?" on the voter's token once they voted;
  - "Majority is X" for everyone;
  - no vote sounds for those who don't receive the hands.
- [X] T016 [US1] Write a Playwright test in `e2e/tests/traits.spec.ts`: a storyteller and two players. In a secret vote, one player votes. The other player sees no hand and no count; the voter sees their grey hand and "?"; the storyteller sees the count.

## Phase 5: User Story 2, multipliers (P1)

**Goal**: a face-up multiplier token multiplies that seat's vote. The count jumps by the multiplied amount.

**Independent test**: with ×3 on a seat, two earlier votes plus that seat give 5. Negative values and zero work too, and several tokens multiply together.

- [X] T017 [P] [US2] Write failing core tests in `core/tests/traits_votes.rs`:
  - ×3, ×2 with ×3, ×-1 and ×0;
  - an upside-down token counts as absent;
  - the weight is fixed when the pointer passes, so moving the token afterwards doesn't change the count;
  - `count_at` and `total` use the weights;
  - an execution vote compares the weighted total with the majority.
- [X] T018 [US2] Add `Nomination.weights` (data-model.md "Nomination.weights"), set as the pointer passes each seat, in `core/src/game/live_vote.rs`. Make `total`, `count_at` and `counted` sum the weights. Close votes by the weighted total in `core/src/game/day.rs`.
- [X] T019 [US2] Show the running count with weights in `app/src/board/pointer.rs` and `app/src/board/day.rs`, for those who receive it.
- [X] T020 [US2] Add to `e2e/tests/traits.spec.ts`: a ×3 token on a seat. After two hands, that player's hand moves the count from 2 to 5.

## Phase 6: User Story 9, extra hands (P2)

**Goal**: a dead player with the token in their own notes may raise up to `value` hands. The storyteller's token decides whether they count.

**Independent test**: each of the four cases in FR-081 gives the expected count and final vote.

- [X] T021 [P] [US9] Write failing core tests in `core/tests/traits_votes.rs`:
  - `RaiseHand { hands: 2 }` is refused from the living, from anyone without the note, and above `value`;
  - note plus storyteller token: counts 2, final vote kept;
  - note only: counts 1, final vote spent;
  - storyteller token only: an ordinary dead vote;
  - upside-down tokens count as absent;
  - hands combine with multipliers (hands first, then multiplied);
  - the player's own screen has `extra_hands` from their notes only, whatever the storyteller's tokens are (FR-082).
- [X] T022 [US9] Add `hands` to `RaiseHand` in `core/src/command.rs`. Add `Nomination.hands` and `Nomination.free` (data-model.md "Nomination.hands", "Nomination.free") in `core/src/game/live_vote.rs`. Keep final votes of `free` seats in `core/src/game/day.rs` `close()`.
- [X] T023 [US9] Add `extra_hands` to the player's own screen, worked out in `core/src/session/screens.rs` or `core/src/view/mod.rs` from their notes only.
- [X] T024 [US9] Board, in `app/src/board/pointer.rs` or `app/src/board/day.rs`: a dead player with `extra_hands` chooses 1 to `value` hands. The storyteller sees the number.
- [X] T025 [US9] Add to `tests/traits.rs`: a player's received view is the same with and without the storyteller's token on their seat.

## Phase 7: User Story 12, what takes an ability away (P3)

Comes before US11, which uses it.

**Goal**: `noAbility` token texts switch a seat's traits off.

**Independent test**: a face-up "Weakened" token (our example text) on a seat switches its dead-only trait off. Upside down, it doesn't.

- [X] T026 [US12] Add tests to `core/tests/traits.rs`: a `noAbility` token from any character takes the ability away; upside down, it doesn't; with no `noAbility` in the pack, nothing does. Make them pass through `has_ability` in `core/src/game/traits.rs`.

## Phase 8: User Story 11, only the dead vote (P2)

**Goal**: while a `dead-only` character has its ability and is dealt to a living player, only the dead and that player vote in executions. No final votes are spent and no majority is needed.

**Independent test**: a living player other than the holder can't raise a hand; dead votes keep their final vote; exile votes are unchanged.

- [X] T027 [P] [US11] Write failing core tests in `core/tests/traits_votes.rs`:
  - the vote is marked `only_dead` when an execution vote starts, and not if the holder is dead, lacks the ability, or the vote is an exile;
  - other living players are refused;
  - no final votes are spent;
  - the aim is `None` and no majority is needed;
  - a token change during the vote changes nothing.
- [X] T028 [US11] Add `Nomination.only_dead` (data-model.md "Nomination.only_dead") and `Aim::None` in `core/src/game/mod.rs` and `core/src/game/live_vote.rs`. Respect it in `RaiseHand` and in `core/src/game/day.rs` `close()`.
- [X] T029 [US11] Show "No majority is needed" instead of "Majority is X" in `app/src/board/day.rs`. Allow hands only for those who may vote.
- [X] T030 [US11] Add to `e2e/tests/traits.spec.ts`: with the holder alive, a living player has no hand to raise and a dead player keeps their final vote after voting.

## Phase 9: User Story 3, pointing votes (P2)

**Goal**: a storyteller starts a pointing vote from the character. Those taking part point at the same time and see every arrow, with the most pointed-at player in the middle. A 3-2-1 countdown freezes the result. Others see nothing.

**Independent test**: with `global` set to the crows, the crows see each other's arrows live. Pickers and spectators without board access never receive the vote. After the countdown, arrows can't change.

- [X] T031 [P] [US3] Write failing core tests in `core/tests/traits_pointing.rs`:
  - `StartPointing` is refused when the character isn't in play, at the wrong `time`, or during a vote;
  - who takes part is fixed at the start: the `global` character type, dead or alive, or every player;
  - `Point` sets, changes and takes back an arrow, and pointing at oneself is allowed;
  - non-participants are refused;
  - `FreezePointing` then refuses changes once the countdown ends;
  - a seat that leaves takes its arrow and the arrows at it;
  - `EndPointing`;
  - views: participants see every arrow, others have no `pointing` field, storytellers see everything.
- [X] T032 [P] [US3] Write a failing server test in `tests/traits.rs`: non-participants receive nothing, not even an update, while arrows change.
- [X] T033 [US3] Create `core/src/game/pointing.rs` with `PointingVote` (data-model.md "PointingVote.taking_part", "PointingVote.arrows", "PointingVote.frozen_at"). Add `Game.pointing`, and the commands from contracts/live.md in `core/src/command.rs` and `core/src/game/mod.rs`.
- [X] T034 [US3] Filter `pointing` per viewer in `core/src/view/public.rs` and `core/src/view/mod.rs`.
- [X] T035 [US3] Freeze at the end of the countdown with the session clock, as timers do, in `src/sessions/`.
- [X] T036 [US3] Board:
  - "Start pointing" in the character's popover, in `app/src/board/seat.rs` or `app/src/board/mutators.rs`;
  - arrows between seats and the middle count, in `app/src/board/circle.rs` or a new `app/src/board/pointing.rs`;
  - pressing a seat to point, again to take back;
  - the 3-2-1 button for storytellers.
- [X] T037 [US3] Add to `e2e/tests/traits.spec.ts`: two crows and a picker. The crows see each other's arrows and the middle count. The picker sees no arrows. After the countdown, arrows don't move.

## Phase 10: User Story 8, counted as another character type (P2)

**Goal**: a face-up `replace-type` token makes automatic character type lists count the seat as the named character type.

**Independent test**: a crow with the token isn't in the crow message's player list or the crows' pointing vote, and is in the pickers'.

- [X] T038 [P] [US8] Write failing tests:
  - in `core/tests/presets.rs`: `PlayersFrom::CharacterType` leaves out the crow with the token and includes them in the picker list; upside down it doesn't; the storyteller can still edit the list;
  - in `core/tests/traits_pointing.rs`: pointing participation follows the counted-as character type.
- [X] T039 [US8] Use `type_of_seat` from `core/src/game/traits.rs` in `core/src/content/presets.rs` `Preset::fill` and in `core/src/game/pointing.rs`.

## Phase 11: User Story 4, public reminder tokens (P2)

**Goal**: tokens of characters with `reminder` / `public` are shown to everyone. Others are never sent.

**Independent test**: a public token and a private token on one seat: players and spectators receive only the public one, with its words and character.

- [X] T040 [P] [US4] Write failing core tests in `core/tests/secrets.rs`: `PublicSeat.reminders` holds public tokens only, in order, face up or upside down; other tokens and their number never appear for players or spectators.
- [X] T041 [P] [US4] Write a failing server test in `tests/traits.rs`: adding a private token sends players nothing; adding a public one sends it.
- [X] T042 [US4] Add `PublicSeat.reminders` (data-model.md "PublicSeat.reminders") in `core/src/view/public.rs`.
- [X] T043 [US4] Show public tokens on seats for everyone, with the character's picture, in `app/src/board/seat.rs` and `app/src/board/reminders.rs`.
- [X] T044 [US4] Add to `e2e/tests/traits.spec.ts`: a player sees the public token appear and never a private one.

## Phase 12: User Story 10, waking at another's step (P2)

**Goal**: a `takes-turn` token puts its character into the night order at the step of the seat's character, with `when` checked on the holder's seat.

**Independent test**: a token on a seat adds the extra step after that seat's character; with `when` and no matching token on the holder's seat, it doesn't.

- [X] T045 [P] [US10] Write failing core tests in `core/tests/night.rs`:
  - the extra steps come out in night order, on first and other nights;
  - the `when` condition is checked on the holder's seat;
  - upside-down tokens count as absent;
  - a seat whose character doesn't wake gives no step;
  - players never receive the steps.
- [X] T046 [US10] Add the list of extra night steps to `core/src/game/traits.rs`. Use it in `app/src/board/sheets.rs` `lines()`, marked as taking a turn.

## Phase 13: User Story 5, final votes back (P3)

**Goal**: a button on the mutator gives every dead player their final vote back, at the times `time` allows.

**Independent test**: by day, after two dead players voted, both have their final vote again. At night, the button is refused.

- [X] T047 [P] [US5] Write failing core tests in `core/tests/traits.rs`: `GiveFinalVotesBack` is refused when the mutator isn't in play, has no `ghost-votes`, or at the wrong time. Otherwise every dead seat gets its vote back.
- [X] T048 [US5] Add `GiveFinalVotesBack` in `core/src/command.rs` and `core/src/game/mod.rs`. Add the button to the mutator popover in `app/src/board/mutators.rs`, shown only when allowed.

## Phase 14: User Story 6, characters again (P3)

**Goal**: "Send everyone their character" on the mutator shows each player their current character.

**Independent test**: after the storyteller changes a player's character, sending again puts the new one on that player's own screen and nothing about anyone else.

- [X] T049 [P] [US6] Write failing core tests in `core/tests/screens.rs`: with chosen assignments, assigning only puts characters on the board, they can be set by hand before assigning, and `SendCharacters` deals what the board says then, to each seated player only. Without the trait it is refused. (Changed with the user: sending out is the deal, rather than a button on the mutator.)
- [X] T050 [US6] Add `SendCharacters` in `core/src/command.rs`, `core/src/game/setup.rs` and `core/src/session/mod.rs`. Add "Send out characters" to the characters panel in `app/src/board/setup.rs`.
- [X] T051 [US6] Add to `e2e/tests/traits.spec.ts`: a character set by hand reaches the player only when sent out.

## Phase 15: Polish

- [X] T052 [P] Document the new entries and `noAbility` in `specs/002-storyteller-board/contracts/script.md`, and point to [contracts/script.md](./contracts/script.md).
- [X] T053 [P] Update row 007 in `docs/roadmap.md`.
- [X] T054 Check SC-005: a secret vote, a pointing vote and each mutator action take two presses or fewer. Add `aria-label`s and keyboard access for the new buttons and arrows, and add the new controls to `e2e/tests/board-accessibility.spec.ts`.
- [X] T055 Run `cargo fmt --all`, both clippy commands from the plan, `cargo test --workspace`, and the full check `scripts/check`.
- [X] T056 Try the owner's private pack locally, without copying it into the repository. Its import report must list only `open-eyes` (SC-001).

## Dependencies

- **Setup**, then **Foundational**, then **US7**. US7 blocks every other story.
- After US7:
  - US1, then US2, then US9: they share the vote code.
  - US12, then US11.
  - US3, then US8, which uses pointing.
  - US4, US10, US5 and US6 are independent.
- **Polish** comes last.

## Parallel examples

- After T009:
  - T010 and T011 (US1 tests);
  - T031 and T032 (US3 tests);
  - T040 and T041 (US4 tests);
  - T045, T047 and T049.
  These are different files. Their implementations touch `core/src/command.rs` and `core/src/game/mod.rs`, so run those one at a time.
- T002, T052 and T053 can be done at any time.

## Implementation strategy

1. **MVP**: Setup, Foundational, US7 and US1, to have secret votes on the new trait shape. Stop and check.
2. Then votes: US2, US9, US12, US11.
3. Then pointing: US3, US8.
4. Then US4, US10, US5 and US6, and the polish.
