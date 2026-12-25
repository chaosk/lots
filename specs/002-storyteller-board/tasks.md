# Tasks: Storyteller Board

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included, because the plan requires them. Write each story's tests first and see them fail.

**Format**: `[ID] [P?] [Story?] Description`. `[P]` means the task can be done alongside others next to it.

## Phase 1: Setup

- [x] T001 Add the `core` crate (`lots-core`) with no network, storage, clock or randomness in `Cargo.toml` and `core/Cargo.toml`
- [x] T002 Prove the circle: place 5 to 20 seats in any window, and move or swap them by mouse, touch and menu, in `app/src/board/geometry.rs` and `app/src/board/circle.rs`, tried in a temporary page with real touch events
- [x] T003 [P] Put the original example pack and script in `content/example/`

**Checkpoint**: Dragging works by mouse and touch. If it does not, stop and review the browser framework.

## Phase 2: Foundations

Every story depends on this phase.

- [x] T004 Create the tables for content, library entries and saved games, following `data-model.md` Saved session.version, Saved session.format version and Saved session.storyteller gone since, in `migrations/20261217090000_games/`, and describe them in `src/schema.rs`
- [x] T005 [P] Define parts, commands, warnings and refusals from contracts/api.md in `core/src/part.rs` and `core/src/command.rs`
- [x] T006 [P] Define the live messages and HTTP bodies from contracts/api.md in `types/src/sessions.rs`

## Phase 3: Import a rules pack and a script (User Story 1, P1)

**Goal**: Import both files and see the combined characters.

**Independent test**: Import an invented pack, then a script that mixes characters from both, and check the list.

- [x] T007 [P] [US1] Write failing tests for packs, scripts, combining them, night order and every refusal in contracts/rules-pack.md and contracts/script.md in `core/tests/content.rs`
- [x] T008 [P] [US1] Write failing tests for saving, listing and deleting files, limits, and refusing other people and admins (FR-038 to FR-041) in `tests/library.rs`
- [x] T009 [US1] Read, check and combine packs and scripts in `core/src/content/`
- [x] T010 [US1] Save, list and delete files in `src/sessions/library.rs`
- [x] T011 [US1] Build the library page, importing from the device or pasted text, in `app/src/pages/library.rs`
- [x] T012 [US1] Test importing good and broken files in `e2e/tests/library.spec.ts`

## Phase 4: Seat players and deal characters (User Story 2, P1)

**Goal**: A dealt game on a live board.

**Independent test**: Set up a game for eight people and confirm that every seat has one of the chosen characters.

- [x] T013 [P] [US2] Write failing tests for seats, shuffling, choosing, assigning, dealing and bluffs, following `data-model.md` Game.chosen assignments, Game.bluffs, Seat.dealt character and Seat.alignment, in `core/tests/setup.rs`
- [x] T014 [P] [US2] Write failing tests for starting, opening, listing, replacing and deleting games, for who may connect, for commands sent twice, for views numbered per connection and for closing on sign-out, block and deletion (FR-038 to FR-043) in `tests/sessions.rs` and `tests/live.rs`
- [x] T015 [US2] Implement seats, setup and dealing in `core/src/game/`
- [x] T016 [US2] Build the board view in `core/src/view.rs`
- [x] T017 [US2] Save games with a version check in `src/sessions/store.rs`, and run each in one task in `src/sessions/live.rs`
- [x] T018 [US2] Connect browsers and check their device and part for every command in `src/sessions/socket.rs`
- [x] T019 [US2] List, start, replace and delete games over HTTP in `src/sessions/mod.rs`
- [x] T020 [US2] Keep the browser in step, read-only while disconnected, in `app/src/board/link.rs`
- [x] T021 [US2] Build the game list in `app/src/pages/home.rs` (now T052), and the board with its circle, seat and setup panels in `app/src/pages/board.rs` and `app/src/board/`
- [x] T022 [US2] Test setting up and dealing, by mouse, touch and keyboard, in `e2e/tests/board-setup.spec.ts`

**Checkpoint**: A storyteller can deal a game and come back to it.

## Phase 5: Run the night (User Story 3, P1)

- [x] T023 [P] [US3] Write failing tests for phases, the night order, ticks and markers, following `data-model.md` Marker, in `core/tests/night.rs`
- [x] T024 [US3] Implement phases, the night order and markers in `core/src/game/`
- [x] T025 [US3] Build the night panel and marker picker in `app/src/board/night.rs` and `app/src/board/markers.rs`

## Phase 6: Mark and announce deaths (User Story 4, P1)

- [x] T026 [P] [US4] Write failing tests for deaths and returns to life by night and day, following `data-model.md` Seat.life and Seat.unannounced change, in `core/tests/deaths.rs`
- [x] T027 [US4] Implement marking, unmarking and announcing in `core/src/game/`
- [x] T028 [US4] Show unannounced deaths and offer death reminders in `app/src/board/`
- [x] T029 [US4] Test a night with deaths and reminders in `e2e/tests/board-night.spec.ts`

## Phase 7: Run the day (User Story 5, P2)

- [x] T030 [P] [US5] Write failing tests for nominations, hints, ties, final votes, warnings, executions and the timer, following `data-model.md` Nomination.required number, in `core/tests/day.rs`
- [x] T031 [US5] Implement votes, hints, the block, executions and the timer in `core/src/game/`
- [x] T032 [US5] Build the day panel and timer in `app/src/board/day.rs` and `app/src/board/timer.rs`

## Phase 8: Correct, resume and review (User Story 6, P2)

- [x] T033 [P] [US6] Write failing tests for going back, cancelling, the reveal, and saving and reopening at any point in `core/tests/recovery.rs`
- [x] T034 [P] [US6] Write failing tests for restarts during a vote, and for deleting games 15 minutes after the storyteller has gone, with running countdowns kept and a minute of grace after a restart (FR-044), in `tests/restart.rs`
- [x] T035 [US6] Implement going back and the reveal in `core/src/game/`
- [x] T036 [US6] Delete abandoned games in `src/sessions/sweep.rs`
- [x] T037 [US6] Build the reveal and result in `app/src/board/reveal.rs`
- [x] T038 [US6] Test losing the connection, stopping the server during a vote and the reveal in `e2e/tests/board-recovery.spec.ts`

## Phase 9: Travellers, mutators and other changes (User Story 7, P2)

- [x] T039 [P] [US7] Write failing tests for travellers, exile votes, mutators and independent corrections in `core/tests/travellers.rs`
- [x] T040 [US7] Implement travellers, exiles and mutators in `core/src/game/`
- [x] T041 [US7] Add travellers and mutators to the board in `app/src/board/`
- [x] T042 [US7] Test a day with both kinds of vote in `e2e/tests/board-day.spec.ts`

## Phase 10: Create a session, then choose its files (User Story 8, P1)

Added on 2026-12-16, after the server was built. It changes the server work in T004, T014 and T017 to T019, and
the pages in T011 and T021. "Games" became "sessions" wherever the lasting thing is meant.

**Goal**: One button opens a session, and everything else happens inside it.

**Independent test**: With a new account, create a session without touching anything, use the example files and deal.

- [x] T047 [P] [US8] Write failing tests for tidying, refusing and making session codes in `types/src/sessions.rs`
- [x] T048 [P] [US8] Write failing tests for a game without files, and for keeping seats and names when files change, in `core/tests/sessions.rs`
- [x] T049 [P] [US8] Write failing tests for creating sessions, taken codes, limits, the example files, remembering the last files (FR-047), confirming only a real loss (FR-023) and codes that can't be told apart (FR-040, FR-049) in `tests/sessions.rs`
- [x] T050 [US8] Implement session codes in `types/src/sessions.rs`, and games without files in `core/src/game/`
- [x] T051 [US8] Turn saved games into sessions, following `data-model.md` Session.code, Session.pack, script and Last choice, in `migrations/20261218090000_rooms/` and `src/sessions/`
- [x] T052 [US8] Create, reopen and delete sessions on the front page in `app/src/pages/home.rs`
- [x] T053 [US8] Choose, import and change files inside the session in `app/src/board/files.rs`
- [x] T054 [US8] Test a new member's first session, typed and taken codes, and the remembered files in `e2e/tests/sessions.spec.ts`

## Phase 10b: Looking at files (US1, added after the first try-out)

- [x] T055 [US1] Write failing tests for showing and downloading files (FR-050, FR-051), also for other people's (FR-040), in `core/tests/content.rs` and `tests/library.rs`
- [x] T056 [US1] Show and download files in `core/src/content/script.rs` and `src/sessions/library.rs`
- [x] T057 [US1] Build the pages in `app/src/pages/file.rs`, and test them in `e2e/tests/library.spec.ts` and `e2e/tests/board-accessibility.spec.ts`

## Phase 10c: Shortcuts and quicker setup (US2, added after the first try-out)

- [x] T058 [US2] Write failing tests for setup marks, characters kept out of the deal, repeated characters and empty seats (FR-055 to FR-057) in `core/tests/content.rs` and `core/tests/setup.rs`, and implement them in `core/src/`
- [x] T059 [US2] Add the shortcuts, their list and the switch (FR-052, FR-053) in `app/src/board/keys.rs`
- [x] T060 [US2] Accept pasted files (FR-054) in `app/src/board/files.rs`, and show the counts and marks in `app/src/board/setup.rs`
- [x] T061 [US2] Test all of it in `e2e/tests/board-keys.spec.ts`

## Phase 10d: Travellers by character (US7, added after the first try-out)

- [x] T062 [US7] Write failing tests for seats that become travellers' and back (FR-028) in `core/tests/travellers.rs`, and implement them in `core/src/game/setup.rs`
- [x] T063 [US7] Replace the traveller form with the character field of a seat in `app/src/board/seat.rs`, and test it in `e2e/tests/board-day.spec.ts`

## Phase 10e: Sheets and the state of the game (US2 and US3, added after the first try-out)

- [x] T064 [US3] Show the characters on the script and both night orders beside the circle (FR-058, FR-059) in `app/src/board/sheets.rs`, and what tonight leaves to do in `app/src/board/night.rs`
- [x] T065 [US2] Show the phase, the players alive and the usual characters (FR-060) in `app/src/board/faces.rs`
- [x] T066 [US3] Test them in `e2e/tests/board-sheets.spec.ts` and `e2e/tests/board-night.spec.ts`

## Phase 10f: Layout and setup after the second try-out (US2, US3 and US6)

- [x] T067 [US2] Draw a true circle (FR-007), and swap or move seats by where they are dropped (FR-031), with tests, in `app/src/board/geometry.rs` and `app/src/board/circle.rs`
- [x] T068 [US3] Open and close the lists without buttons of their own (FR-061) in `app/src/board/sheets.rs`
- [x] T069 [US2] Put the controls on the left in the order of their keys (FR-063), mutators in a part of their own in `app/src/board/mutators.rs`, and leave seats without a character empty (FR-064) in `app/src/board/faces.rs`
- [x] T070 [US8] Replace the site's header inside sessions, hide the session's code and copy its link (FR-062), and show a lost connection beside the phase (FR-060), in `app/src/board/mod.rs` and `app/src/board/faces.rs`
- [x] T071 [US2] Choose characters at a glance in place of the circle (FR-055) in `app/src/board/setup.rs`
- [x] T072 [US6] End the game from its own button and question (FR-033) in `app/src/board/reveal.rs`
- [x] T073 Test all of it in `e2e/tests/board-setup.spec.ts`, `board-keys.spec.ts`, `board-recovery.spec.ts` and `sessions.spec.ts`

## Phase 10g: Rules for pairs of characters (US1 and US2, added after the second try-out)

- [x] T074 [US1] Write failing tests for pair rules from packs and scripts (FR-065) in `core/tests/content.rs`, and read them in `core/src/content/`
- [x] T075 [US2] Show them in the characters sheet, the game's details, setup and a player's details (FR-065, FR-066) in `app/src/board/pairs.rs`, and in the library in `app/src/pages/file.rs`
- [x] T076 [US2] Test them in `e2e/tests/board-pairs.spec.ts`, with original examples in `content/example/`

## Phase 10h: A simpler circle (US2, added after the third try-out)

- [x] T077 [US2] Turn the two drop areas of a seat around and match them to its shape (FR-031) in `app/src/board/geometry.rs`
- [x] T078 [US2] Arrange the circle whenever its controls are open, with one button to add a seat and names in a seat's details (FR-031, FR-057) in `app/src/board/people.rs` and `app/src/board/seat.rs`
- [x] T079 [US2] Show the script and rules pack beside the phase (FR-060), and drop the headings of the lists (FR-061), in `app/src/board/faces.rs` and `app/src/board/sheets.rs`

- [x] T080 [US2] Allow repeated characters only where the content does (FR-056), with failing tests first in `core/tests/setup.rs`, and count them in `app/src/board/setup.rs`

## Phase 10i: Characters, bluffs and mutators (US2, added after the fourth try-out)

- [x] T081 [US2] Say "character" instead of "role" everywhere, and "assign" instead of "deal" on the screen (FR-070), with a migration for stored files and sessions in `migrations/20261219090000_characters/`
- [x] T082 [US2] Show bluffs and mutators in sheets on the left of the circle (FR-067, FR-068) in `app/src/board/sheets.rs`, instead of in the controls and the middle of the circle
- [x] T083 [US2] Choose bluffs in the same view as characters (FR-067) in `app/src/board/setup.rs`, with tests in `e2e/tests/board-setup.spec.ts`
- [x] T084 [US2] Let a rules pack say which character types see bluffs (FR-069), with failing tests first in `core/tests/content.rs`

## Phase 10j: Simpler votes (US5, added after the fourth try-out)

- [x] T085 [US5] Remove the block, the hints about results and the separate step for executions (FR-015), in `core/src/game/day.rs` and `app/src/board/day.rs`
- [x] T086 [US5] List every nomination in a table opened from the top of the screen (FR-071) in `app/src/board/history.rs`, with tests in `e2e/tests/board-day.spec.ts`

## Phase 10k: A key for the night order (US3, added after the fourth try-out)

- [x] T087 [US3] Open tonight's or the next night's order with O (FR-052) in `app/src/board/keys.rs`, with a test in `e2e/tests/board-sheets.spec.ts`

## Phase 10l: The session's code out of sight (US8, added after the fourth try-out)

- [x] T088 [US8] Move the code and its link from the top of the screen to a dialog (FR-062) in `app/src/board/about.rs`, with a test in `e2e/tests/sessions.spec.ts`

## Phase 10m: Controls that make way (US2 to US5, added after the fourth try-out)

- [x] T089 [US2] Hide the controls once the game starts or on request (FR-072) in `app/src/board/mod.rs` and `app/src/board/desk.rs`, with a test in `e2e/tests/board-keys.spec.ts`
- [x] T090 [US5] Announce, nominate and vote in the circle (FR-035, FR-073) in `app/src/board/day.rs`, instead of in the controls

## Phase 10n: When a night or a day began (US3, added after the fifth try-out)

- [x] T091 [US3] Keep and show when a night or a day began (FR-060) in `core/src/game/night.rs` and `app/src/board/faces.rs`, with tests in `core/tests/recovery.rs` and `e2e/tests/board-sheets.spec.ts`

## Phase 10o: Trays that open on their own (US2 and US7, added after the sixth try-out)

- [x] T092 [US7] Show mutators as tokens like bluffs, each in a tray of its own (FR-067, FR-068), in `app/src/board/trays.rs`, with tests in `e2e/tests/board-day.spec.ts` and `e2e/tests/notes.spec.ts`
- [x] T093 [US2] Let the circle slide to its new place from where it was (FR-063) in `app/src/board/circle.rs`, with a test in `e2e/tests/board-sheets.spec.ts`
- [x] T094 [US2] Leave seats with only a number where they are when shuffling (FR-031) in `core/src/game/circle.rs`, with a failing test first in `core/tests/setup.rs`
- [x] T095 [US3] Open tonight's order with names only (FR-059) in `app/src/board/sheets.rs`, with a test in `e2e/tests/board-sheets.spec.ts`
- [x] T096 [US6] Return to the board once the reveal is finished (FR-033) in `app/src/board/mod.rs`, `reveal.rs` and `seat.rs`, with tests in `e2e/tests/board-recovery.spec.ts` and `e2e/tests/reveal.spec.ts`

## Phase 10p: Less at the top, and day and night (US2, US3, US6 and US8, added after the seventh try-out)

- [x] T097 [US3] Change the phase with one button that also goes back (FR-074) in `app/src/board/mod.rs` and `desk.rs`, with a test in `e2e/tests/board-night.spec.ts`
- [x] T098 [US8] Put leaving into the session's dialog and cover the code there (FR-062) in `app/src/board/about.rs`, with tests in `e2e/tests/sessions.spec.ts` and `e2e/tests/board-keys.spec.ts`
- [x] T099 [US5] Close dialogs that ask nothing with a press outside (FR-078) in `app/src/board/dialogs.rs`, with a test in `e2e/tests/board-day.spec.ts`
- [x] T100 [US3] Give day and night their own colours, sun and moon (FR-076) in `app/style/main.css` and `app/src/board/sky.rs`, with a test in `e2e/tests/board-sheets.spec.ts`
- [x] T101 [US2] Slide the controls, trays and lists in and out (FR-077) in `app/src/board/slide.rs`, with a test in `e2e/tests/board-sheets.spec.ts`
- [x] T102 [US6] Clear the board without removing seats (FR-075) in `app/src/board/people.rs`, with a test in `e2e/tests/board-recovery.spec.ts`

## Phase 10q: Characters to choose from as tokens (US2, added after the eighth try-out)

- [x] T103 [US2] Show the characters to choose from as tokens, at most seven in a row, with a button that shuffles each character type (FR-055), in `app/src/board/setup.rs`, with a test in `e2e/tests/board-setup.spec.ts`

## Phase 11: Finish

- [x] T043 [P] Check generated games against every rule listed in data-model.md, and the core against built-in character type or character IDs, in `core/tests/rules.rs`
- [x] T044 [P] Pass automated accessibility checks and keyboard-only use in light and dark, at desktop, tablet and phone size, in `e2e/tests/board-accessibility.spec.ts`
- [x] T045 Update contracts/, quickstart.md and `SELF-HOSTING.md` to match what was built
- [x] T046 Run the quickstart in Chromium and WebKit, and look at the board in light and dark at each size

## Order

```text
Setup -> Foundations -> Import (US1) -> Set up and deal (US2)
                                          |-> Night (US3) -> Deaths (US4)
                                          |-> Day (US5) -> Travellers (US7)
                                          `-> Recovery (US6), after US3 and US5
Import and set up -> Sessions (US8)
All stories -> Finish
```

## Working in Parallel

- **Setup**: T003 beside T002
- **Foundations**: T005 and T006
- **Within a story**: the core tests beside the server tests
- **After US2**: the core work for US3 and US5

## Strategy

1. **First useful version**: Phases 1 to 6. A storyteller can deal, run nights and mark deaths.
2. **A full rehearsal**: add the day, the reveal and travellers.
3. **One-button sessions**: Phase 10.
4. **Ready for feature 003**: Phase 11.
