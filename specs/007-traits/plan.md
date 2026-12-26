# Implementation Plan: Traits

**Branch**: `007-traits` | **Date**: 2026-12-19 | **Spec**: [spec.md](./spec.md)

## Summary

Every `special` entry becomes a `Trait` in the core. Each trait is read in one place, together with its options (`value`, `time`, `global`, `when`). Characters keep a list of traits instead of one field per feature. The rest of the core asks that list questions, such as "is a secret vote offered here" or "what does this seat's vote count".

This feature adds eleven behaviours on top:

- secret votes
- multipliers
- extra hands
- dead-only votes
- final votes back
- pointing votes
- public reminder tokens
- counting a seat as another character type
- waking at another character's step
- sending characters again
- the pack's `noAbility` list

Any behaviour that changes what someone may see is filtered where views are built, and tested for each kind of viewer.

## Technical Context

**Language/Version**: Rust 2024 (server, core, shared types, and the browser board through Leptos 0.8 and WebAssembly)

**Primary Dependencies**: axum 0.8, diesel_async, tokio, Leptos 0.8, cargo-leptos. No new dependencies.

**Storage**: PostgreSQL. The game is saved as JSON, so the new fields of `Nomination`, `Game` and `Seat` take `#[serde(default)]`. Content is read again from the saved pack and script, so `Character` can change shape freely. No migration.

**Testing**: `cargo test` for the core (rules, written first) and for the server (what each viewer receives). Playwright for the board.

**Target Platform**: Linux server; current desktop and phone browsers.

**Project Type**: Web application in one Cargo workspace (`core`, `types`, `src`, `app`, `e2e`).

**Performance Goals**: Arrows reach everyone taking part within one second (SC-004). They use the same path as hands do today.

**Constraints**: Principle II for secret votes, pointing votes and reminder tokens. Principle III: the app counts and shows; the storyteller decides.

**Scale/Scope**: 12 user stories; about 20 commands and view fields; changes to the board's vote, popovers, night order and notes.

## Constitution Check

| Principle | How this plan meets it |
|---|---|
| I. No third-party content | Entry names are those of the public script format, plus LOTS's own (`replace-type`, `extra-hands`, `takes-turn`, `dead-only`, `noAbility`). Tests and the example pack use our own characters and character types. The owner's private pack stays outside the repository. |
| II. Hidden information stays hidden | Views are filtered in `core/src/view`. Three things never leave the server for players, or for spectators without board access: a secret vote's voters and totals, pointing votes for those not taking part, and reminder tokens that aren't public. The extra-hands choice depends only on the player's own note, so a player's screen never reflects the storyteller's tokens. Server tests cover every kind of viewer (FR-005). The deliberate signals are written in the spec: that a vote is secret, pointing players seeing each other's arrows, and public tokens. |
| III. The storyteller decides | Traits come only from script data (FR-001). Vote counts and pointing results are shown, never acted on. Dead-only votes say that no majority is needed and leave the outcome to the storyteller. |
| IV. Games are data | Every trait is a reusable entry that any character can have. The pack's `noAbility` is a setting. Nothing depends on a character's name. |
| V. Sessions are independent | New state lives in the saved game. Countdowns use the session clock, as timers do. |
| VI. Core rules are tested first | Traits, counting, visibility and extra night steps live in `core`. Each starts with a failing test in `core/tests`. |
| VII. Start simple | No new service or table. The existing vote, view and message paths are extended. |

Result: the plan passes, both before and after the design.

## Project Structure

### Documentation (this feature)

```text
specs/007-traits/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/script.md     # the entries, their options and errors
├── contracts/live.md       # commands and view fields
└── tasks.md
```

### Source Code (repository root)

```text
core/src/content/traits.rs       # new: Trait and Time; reading and checking entries
core/src/content/character.rs    # specials read through traits.rs; Character.traits
core/src/content/pack.rs         # noAbility
core/src/content/presets.rs      # character type fill-in uses the counted-as character type
core/src/game/traits.rs          # new: in play, has ability, counted-as character type, extra night steps
core/src/game/live_vote.rs       # secret votes, weights, extra hands, dead-only
core/src/game/day.rs             # closing a vote: weights; final votes kept where free
core/src/game/pointing.rs        # new: pointing votes
core/src/game/mod.rs             # commands; final votes back; send characters again
core/src/command.rs              # new commands
core/src/view/{public,board}.rs  # filtering for each viewer
core/tests/traits_*.rs           # new tests, one file per group of stories
src/sessions/                    # countdown ticks, as vote ticks do
tests/traits.rs                  # server: what each viewer receives
app/src/board/                   # vote switch, popover buttons, arrows, extra hands, public tokens, night order
e2e/tests/traits.spec.ts         # board
docs/                            # the new entries and noAbility in the rules-pack docs
```

**Structure Decision**: Use the existing workspace. Rules and filtering go in `core`, as in every earlier feature.

## Complexity Tracking

None.
