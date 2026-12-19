# Implementation Plan: Neighbour text

**Branch**: `006-neighbour-text` | **Date**: 2026-12-19 | **Spec**: [spec.md](./spec.md)

## Summary

Private text between players already exists (003). This feature limits it to the players directly beside each other. The core library works out each player's neighbours from the seats, the view tells every player who theirs are, the server refuses direct text to anyone else, and the board offers text only to neighbours. Private voice chats keep working with everyone who plays. Nothing new is stored.

## Technical Context

**Language/Version**: Rust 2024 (server, core, shared types, browser board through Leptos 0.8 and WebAssembly)

**Primary Dependencies**: axum 0.8, diesel_async, tokio, Leptos 0.8, cargo-leptos. No new ones.

**Storage**: PostgreSQL, unchanged. Neighbours follow from the seats, which are already saved.

**Testing**: `cargo test` for the core and the server, Playwright for the board

**Target Platform**: Linux server, current desktop and phone browsers

**Project Type**: Web application in one Cargo workspace (`core`, `types`, `src`, `app`, `e2e`)

**Performance Goals**: Neighbours are worked out from at most 20 seats, at the same time as the rest of the view

**Constraints**: Principle II. A refused message leaves no trace for anyone, including the passing animation

**Scale/Scope**: One rule in the core, one check on the server, three places in the board

## Constitution Check

| Principle | How this plan meets it |
|---|---|
| I. No third-party content | Only our own wording. No content is added. |
| II. Hidden information stays hidden | Seats and who sits in them are public, so neighbours reveal nothing. A refused message is answered only to its writer, who already knows what they wrote, and nobody sees it pass. The deliberate public signal, a message passing between two seats, is in 003 FR-055 and unchanged. Server tests check what each kind of viewer receives. |
| III. The storyteller decides | Storytellers still read every conversation and can move seats, which changes neighbours. |
| IV. Games are data | The owner chose a fixed rule for every game. The rule uses only seats, which every game has. If a game ever needs another rule, it becomes a 007 trait. |
| V. Sessions are independent | No state is added. Neighbours are worked out from the saved session. |
| VI. Core rules are tested first | The neighbour rule lives in `core` and starts with failing tests in `core/tests`. |
| VII. Start simple | No new service, table or message type. One field is added to an existing view. |

Result: passes, before and after the design.

## Project Structure

### Documentation (this feature)

```text
specs/006-neighbour-text/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/text.md
└── tasks.md
```

### Source Code (repository root)

```text
core/src/session/people.rs    # neighbours(who), and Fellow.beside
core/src/view/mod.rs          # the player's view carries it (no change in shape apart from the field)
core/tests/neighbours.rs      # new: the rule, from the outside
src/sessions/chat.rs          # Channel::of refuses direct text to anyone not beside
tests/chat.rs                 # server: refused, unseen, not passed; follows a swap
app/src/board/chat.rs         # contacts, TalkTo and the composer use `beside`
app/style/main.css            # the note in a conversation that can't be written to
e2e/tests/text.spec.ts        # the buttons and the note
specs/003-remote-sessions/spec.md, docs/roadmap.md, docs/remote-play-notes.md  # point to 006
```

**Structure Decision**: The existing workspace. The rule goes in `core`, so that the server check and the board's buttons agree.

## Complexity Tracking

None.
