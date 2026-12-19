# Tasks: Neighbour text

**Input**: [plan.md](./plan.md), [spec.md](./spec.md), [data-model.md](./data-model.md), [contracts/text.md](./contracts/text.md)

**Tests**: required by Principles II and VI. They come first in each story.

## Phase 1: Setup

No setup. The workspace exists.

## Phase 2: Foundational

- [X] T001 Write failing tests for neighbours in core/tests/neighbours.rs: five players, an empty seat skipped, a dead player kept, first and last seats beside each other, two players listed once, one player with none, storytellers and spectators with none (data-model.md Neighbour)
- [X] T002 Add `Session::neighbours(who)` and `Fellow.beside` in core/src/session/people.rs, so that T001 passes (data-model.md Fellow.beside)

## Phase 3: User Story 1 - Pass a word to a neighbour (P1)

**Goal**: players text only their neighbours, and the server refuses anything else without a trace.

**Independent test**: five seated players; the third can text the second and fourth, and a message to the first is refused and unseen.

- [X] T003 [US1] Extend tests/chat.rs with a circle of five: `beside` in each view, a message to a neighbour accepted and passed, one to a player further away refused with nothing kept, sent or passed to anyone, storytellers included
- [X] T004 [US1] Refuse direct text to anyone not beside in `Channel::of`, src/sessions/chat.rs, with "You can write only to the players beside you." (contracts/text.md)
- [X] T005 [US1] Offer text only to neighbours in app/src/board/chat.rs: `contacts` for players, and in `TalkTo` the envelope only on neighbours, with the voice button on every fellow
- [X] T006 [US1] Update e2e/tests/text.spec.ts: after [Enter], the envelope only on neighbours and storytellers, the voice button on every player

## Phase 4: User Story 2 - Neighbours change when seats change (P2)

**Goal**: who can be written to follows the seats, and earlier conversations stay readable.

**Independent test**: swap a neighbour across the circle; writing to them is refused, the old messages stay, new neighbours can be written to.

- [X] T007 [US2] Add to tests/chat.rs: after a storyteller swaps seats, `beside` changes for everyone involved, and the server follows it
- [X] T008 [US2] In app/src/board/chat.rs, show "You can write only to the players beside you." instead of the writing field in a conversation with someone not beside (the existing note style was enough)
- [X] T009 [US2] Add to e2e/tests/text.spec.ts: after someone sits down between two players, the earlier conversation shows the note and the envelope is on the new neighbour

## Phase 5: Polish

- [X] T010 Point to 006 from specs/003-remote-sessions/spec.md FR-054 and the 003 contract, and mark 006 in docs/roadmap.md and docs/remote-play-notes.md
- [X] T011 Run `scripts/check`

## Dependencies

T001 → T002 → US1 (T003 → T004, T005 → T006) → US2 (T007, T008 → T009) → T010, T011. US2 needs only T002 and T004.
