# Implementation Plan: Night Communication

**Branch**: `004-night-communication` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

## Summary

Let storytellers send private messages at night, built from blocks, and let players reply. Presets from
the rules pack fill in common ones. Storytellers can look back at the whole game and send an edited copy
of the board.

Messages travel inside the views from feature 003, so they follow the same rules for who sees what.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024

**Primary Dependencies**: As in features 001 to 003. Nothing new is planned

**Storage**: PostgreSQL: the session's state. No new table

**Testing**: `cargo test` with proptest for the core; server tests that record real connections;
Playwright with several browsers at once

**Target Platform**: As in feature 003. Reading and replying must work on phones

**Project Type**: Web application

**Performance Goals**: A message reaches a connected player within 500 ms on a normal home connection

**Constraints**: Nobody but the recipients and those who can see the board may receive any sign of a
message. Available only at night

**Scale/Scope**: Up to 20 recipients per message

## Constitution Check

Checked against constitution 1.0.2.

| Principle | Before research | After design |
|---|---|---|
| I. No third-party content | Pass | Pass. LOTS has no built-in phrases. The example pack's are original |
| II. Hidden information | Pass | Pass. Messages exist only in the views allowed to show them. Recipients have separate IDs. Notifications are silent and stay on the page |
| III. The storyteller decides | Pass | Pass. Presets are starting points, replies are never interpreted, and warnings can be overridden |
| IV. Games are data | Pass | Pass. Presets come from the pack or character |
| V. Sessions are independent | Pass | Pass. The session's task handles its messages, which are saved with it |
| VI. Core rules tested first | Pass | Pass. Sending, replying, expiry, presets and copies are in `lots-core` |
| VII. Start simple | Pass | Pass. One request is new. No new table, service or dependency |

## Project Structure

### Documentation (this feature)

```text
specs/004-night-communication/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/messages.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
core/src/
├── messages.rs           # Blocks, board copies and their limits
├── content/presets.rs    # Presets in packs and characters, and filling them in
├── session/letters.rs    # Sending, opening, replying, and who sees what
└── view/                 # Messages in the player and board views
src/sessions/mod.rs       # The request for earlier nights
app/src/board/
├── blocks.rs             # What a message looks like, while it is written and for the player
├── compose.rs            # Putting a message together: parts, presets and choices
├── night.rs              # A player's window for the storytellers, and the marks on tokens
├── received.rs           # A player's messages and replies
└── copy.rs               # A copy of the board: what it looks like, and changing it
content/example/          # Original example presets
tests/night.rs
e2e/tests/messages.spec.ts
```

**Structure Decision**: The layout from feature 003. The board copy has a small circle of its own, because the live one follows the game.

## How It Works

1. The storyteller wakes a player from their token, then presses presets and single blocks. The browser fills
   in presets, asks for what they need, and draws the parts with the same component as for the player.
2. The session's task checks that it is night, that each seat has a person and that the blocks are valid.
   It creates one delivery per person and saves.
3. Recipients' views now contain the delivery, so their browsers open it. Other views are
   the same as before, so nothing is sent.
4. Opening and replying are commands too. They change only that person's view and the board.
5. When the night ends, player views no longer include its messages. The board shows those of the newest
   night that has any, and earlier ones are requested.

## Changes to Earlier Features

| Feature | Change |
|---|---|
| 002 | Rules packs and characters accept `messages`. Feature 002 describes the field in its [contract](../002-storyteller-board/contracts/rules-pack.md#night-messages) |
| 003 | Player and board views gain messages. Commands can be up to 64 KB |

## Build Order

Features 001 to 003 come first.

1. Core: blocks, deliveries, replies, expiry and views, with the tests for leaks
2. Sending, reading and replying, saved in the session
3. Presets, with examples in the example pack
4. Several recipients, history and the warning before ending the night
5. Board copies
6. A full rehearsal with a real group

After step 2, storytellers no longer need another app for night information.

## Risks

| Risk | Response |
|---|---|
| Writing messages is too slow during a real night | Time it against SC-001 in a rehearsal, and put the likely presets first |
| Players miss silent notifications | Open messages by themselves, and show storytellers what is unopened |
| Players give themselves away by typing or clicking in the call | Replies work by tapping. The app cannot prevent the rest |
| The board copy editor grows as large as the board | Allow only changing and removing, not moving or adding seats |

## Complexity Tracking

No violations.
