# Tasks: Night Communication

**Input**: [plan.md](./plan.md), [spec.md](./spec.md), [data-model.md](./data-model.md),
[contracts/messages.md](./contracts/messages.md), [research.md](./research.md)

Tests come first, as the constitution asks. `[P]` tasks touch different files and can run in parallel.

## Phase 1: Foundation

- [X] T001 Define blocks, board copies and their limits, following `data-model.md` Blocks and Board copy, in `core/src/messages.rs`
- [X] T002 Add the commands, refusals and warning of `contracts/messages.md` in `core/src/command.rs` and `core/src/part.rs`
- [X] T003 Raise the size of messages from browsers to 64 KB in `src/sessions/socket.rs`

## Phase 2: Tell a player something, and reply (User Stories 1 and 2, P1)

**Independent test**: At night, send one player a message and answer it. Nobody else receives anything.

- [X] T004 [P] [US1] Write failing tests for sending, opening, replying and expiry, following `data-model.md` Life of a message, in `core/tests/messages.rs`
- [X] T005 [P] [US1] Add messages to the generated sessions that compare everyone else's views, in `core/tests/secrets.rs`
- [X] T006 [US1] Implement sending, opening and replying in `core/src/session/letters.rs`
- [X] T007 [US1] Put messages in the player and board views in `core/src/view/`
- [X] T008 [US1] Test over real connections that only recipients hear anything, in `tests/night.rs`
- [X] T009 [US1] Draw blocks the same way for the preview and the player in `app/src/board/blocks.rs`
- [X] T010 [US1] Write messages in a tray, from a player's details or with N (FR-021), in `app/src/board/night.rs`, `trays.rs`, `seat.rs` and `keys.rs`
- [X] T011 [US2] Notify players, and let them read and reply, in `app/src/board/received.rs`
- [X] T012 [US2] Test both sides in `e2e/tests/messages.spec.ts`

## Phase 3: Presets (User Story 3, P2)

**Independent test**: Import a pack with presets, send one as it is and one changed.

- [X] T013 [P] [US3] Write failing tests for reading presets and filling them in, following `contracts/messages.md`, in `core/tests/presets.rs`
- [X] T014 [US3] Read presets in packs and characters, and fill them in, in `core/src/content/presets.rs`
- [X] T015 [US3] Offer them while writing in `app/src/board/night.rs`
- [X] T016 [US3] Add original presets to `content/example/lighthouse.pack.json`, and describe the field in `specs/002-storyteller-board/contracts/`

## Phase 4: Several players, and looking back (User Stories 4 and 5, P2)

**Independent test**: Write to two players, neither can tell. Look back after two nights.

- [X] T017 [P] [US4] Write failing tests that a message to several looks the same to each, in `core/tests/messages.rs`
- [X] T018 [P] [US5] Write failing tests for the warning before the night ends and for earlier nights, in `core/tests/messages.rs` and `tests/night.rs`
- [X] T019 [US4] Choose several players while writing in `app/src/board/night.rs`
- [X] T020 [US5] Answer the request for earlier nights in `src/sessions/mod.rs`, and show them in `app/src/board/night.rs`
- [X] T021 [US5] Warn about unopened messages in `core/src/session/mod.rs` and `app/src/board/dialogs.rs`, and keep the phase button from taking the night back (FR-022) in `app/src/board/mod.rs`

## Phase 5: A copy of the board (User Story 6, P3)

**Independent test**: Change and remove things in a copy, send it, then change the board.

- [X] T022 [P] [US6] Write failing tests that a copy says nothing about what was removed, in `core/tests/messages.rs`
- [X] T023 [US6] Make, change and confirm a copy in `app/src/board/copy.rs`, and draw it in `app/src/board/blocks.rs`
- [X] T024 [US6] Test it in `e2e/tests/messages.spec.ts`

## Phase 6: Finish

- [X] T025 Pass accessibility checks and keyboard-only use for both sides, in light and dark, on desktop and phone, in `e2e/tests/session-accessibility.spec.ts`
- [X] T026 Remove the messages of a deleted account in `core/src/session/people.rs`, with a test in `core/tests/messages.rs`
- [X] T027 Update the roadmap, notes, shortcuts (002, FR-052) and trays (002, FR-063)
- [X] T028 Run `scripts/check`
- [ ] T029 Go through the quickstart by hand, with a real group

## Phase 7: A window for each player

The owner's changes of 2026-12-17. They replace parts of T009 to T011, T015, T019, T020 and T023.

- [X] T030 Add phrases with a color and picture, general presets, and values that are asked for, in `core/src/messages.rs` and `core/src/content/presets.rs`, with tests in `core/tests/`
- [X] T031 [US1] Write to a player in a window opened with "Wake" (FR-021), and choose players on the circle, in `app/src/board/compose.rs` and `night.rs`
- [X] T032 [US2] Open messages by themselves (FR-004) in `app/src/board/received.rs`, and mark the tokens (FR-007) in `app/src/board/night.rs`
- [X] T033 [US6] Offer a board copy only for characters that see the board (FR-019), in `core/src/content/character.rs` and `app/src/board/compose.rs`
- [X] T035 [US6] Change a copy on a circle like the board's, in `app/src/board/copy.rs`
- [X] T034 Test all of it in `e2e/tests/messages.spec.ts` and `session-accessibility.spec.ts`

## Order

Phase 1, then 2. Phases 3 to 5 need only phase 2. Phase 2 alone replaces another app for night information.
