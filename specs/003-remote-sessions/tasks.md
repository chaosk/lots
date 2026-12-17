# Tasks: Remote Sessions

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Included, because the plan requires them. Write each story's tests first and see them fail.

**Format**: `[ID] [P?] [Story?] Description`. `[P]` means the task can be done alongside others next to it.

Where a task says `app/src/session/`, the code is in `app/src/board/`. See the structure in plan.md.

## Phase 1: Two early proofs

- [X] T001 [P] Prove that a picture already loaded by a page is never asked for again, whatever its host says about caching, in Chromium, Firefox and WebKit, in `e2e/tests/pictures.spec.ts`
- [X] T002 [P] Estimate the server's clock from timed messages in `app/src/board/clock.rs`, and prove that pages with delayed connections agree on it

**Result**: Both hold in Chromium, Firefox and WebKit.

**Checkpoint**: If T001 fails, players see plain tokens until a safe way is found.

## Phase 2: Foundations

Every story depends on this phase. Afterwards the storyteller's board works as before.

- [X] T003 [P] Write failing tests for people, parts and who may do what, for every command and part, in `core/tests/parts.rs`
- [X] T004 [P] Write failing tests that generate sessions which differ only in hidden state, and compare everyone else's views byte for byte, in `core/tests/secrets.rs`
- [X] T005 Put the game inside a session with its people, following `data-model.md` Session.people, Session.locked, Session.removed, Session.invitations, Person.account ID and Person.part, in `core/src/session/mod.rs`, and move parts out of `core/src/game/mod.rs`
- [X] T006 Extend `core/src/part.rs` and `core/src/command.rs` with players, spectators and their commands from contracts/sessions.md
- [X] T007 Build separate public, player, spectator and board views in `core/src/view/`
- [X] T008 Convert saved sessions, and add the tables for session members, spectator messages and vote settings, in `migrations/20261220090000_people/`, `src/schema.rs` and `src/sessions/store.rs`
- [X] T009 Let anyone in a session connect, know who is connected or away, pad messages to players and spectators, and say why someone was taken out, in `src/sessions/live.rs` and `src/sessions/socket.rs`

## Phase 3: Join by link (User Story 1, P1)

**Goal**: People open a link, watch and sit down.

**Independent test**: Share a link with four people, one without an account, and seat three of them.

- [X] T010 [P] [US1] Write failing tests for sitting, leaving, two people choosing one seat, removing people and letting them back in, following `data-model.md` Seat.occupant, in `core/tests/seats.rs`
- [X] T011 [P] [US1] Write failing tests for entering, wrong, old and locked codes, limits, changing the code and listing one's sessions in `tests/entering.rs`
- [X] T012 [US1] Implement seats and their people, locking and removing in `core/src/session/`
- [X] T013 [US1] Enter a session, change its code and list sessions by part over HTTP in `src/sessions/mod.rs`
- [X] T014 [US1] Return to the session after signing in by email or choosing a name in `src/accounts/` and `app/src/pages/`
- [X] T015 [US1] Enter by link or by typing the code on the front page in `app/src/pages/home.rs` and `app/src/pages/session.rs`
- [X] T016 [US1] Show spectators and players the circle, public information and empty seats to sit in, in `app/src/session/`
- [X] T017 [US1] Show storytellers the people in the session, with removing, locking and changing the code, in `app/src/board/about.rs`
- [X] T018 [US1] Test joining, sitting, leaving, locking and removing with several browsers in `e2e/tests/joining.spec.ts`

**Checkpoint**: A group can sit in one circle.

## Phase 4: Characters and the public game (User Story 2, P1)

**Independent test**: Record everything sent to a player and a spectator, and find only what they may see.

- [X] T019 [P] [US2] Write failing tests for sending characters once, travellers, and changes that must reach nobody, following `data-model.md` Player's screen.own character and Player's screen.own alignment, in `core/tests/screens.rs`
- [X] T020 [P] [US2] Record everything on real connections while only hidden things change in `tests/secrets.rs`
- [X] T021 [US2] Send characters to screens in `core/src/session/screens.rs`
- [X] T022 [US2] Load every picture on the script on entering, and show one's own character, the character list and how the game stands, in `app/src/session/`
- [X] T023 [US2] Add sending out characters to the board in `app/src/board/setup.rs`
- [X] T024 [US2] Test what each person sees in `e2e/tests/playing.spec.ts`

## Phase 5: Live votes (User Story 3, P1)

**Independent test**: Run a vote with eight players, one dead without a final vote and one disconnected.

- [X] T025 [P] [US3] Write failing tests for the order, countdown, locks, pausing, restarting, corrections and final votes, following `data-model.md` Live vote.order, Live vote.countdown, Live vote.time per seat, Live vote.hands and Live vote.locked up to, in `core/tests/live_vote.rs`
- [X] T026 [US3] Implement the live vote in `core/src/game/live_vote.rs`
- [X] T027 [US3] Lock choices on time, pause without storytellers and after a restart, and save the personal vote settings, in `src/sessions/live.rs` and `src/sessions/mod.rs`
- [X] T028 [US3] Draw the pointer, hands and countdown for everyone in `app/src/session/pointer.rs`, and control the vote from `app/src/board/day.rs`
- [X] T029 [US3] Test votes with several browsers and a delayed connection in `e2e/tests/voting.spec.ts`

**Checkpoint**: A group can play a whole game with voice in another app.

## Phase 6: Drop out and come back (User Story 4, P1)

**Independent test**: Disconnect one player for two minutes and another for four.

- [X] T030 [P] [US4] Write failing tests for taking over a seat, blank screens and getting one's own back in `core/tests/seats.rs`
- [X] T031 [P] [US4] Write failing tests for reconnecting, restarts, countdowns and being taken out in `tests/coming_back.rs`
- [X] T032 [US4] Implement taking over and freeing seats in `core/src/session/`
- [X] T033 [US4] Show who is away, how long the session is kept, and why someone was taken out, in `app/src/session/` and `app/src/pages/session.rs`
- [X] T034 [US4] Test reloading, taking over and a session that ends in `e2e/tests/coming-back.spec.ts`

## Phase 7: One's own screen (User Story 5, P2)

**Independent test**: Change one's own character and mark two seats. Nobody else receives anything.

- [X] T035 [P] [US5] Write failing tests for notes, markers, bluffs and notes that move with seats, following `data-model.md` Player's screen.notes and Player's screen.bluffs, in `core/tests/screens.rs`
- [X] T036 [US5] Implement notes and bluffs in `core/src/session/screens.rs`
- [X] T037 [US5] Edit one's own character, notes on seats and bluffs in `app/src/session/notes.rs`
- [X] T038 [US5] Test notes, also on a second device, in `e2e/tests/notes.spec.ts`

## Phase 8: Several storytellers (User Story 6, P2)

**Independent test**: Invite a second storyteller, change things from both boards, and step down.

- [X] T039 [P] [US6] Write failing tests for inviting, accepting, stepping down, the last storyteller, and passing on the session (FR-039) in `core/tests/parts.rs` and `tests/coming_back.rs`
- [X] T040 [US6] Implement them in `core/src/session/` and `src/sessions/`
- [X] T041 [US6] Invite from the list of people and answer an invitation in `app/src/board/about.rs` and `app/src/session/`
- [X] T042 [US6] Test two boards in `e2e/tests/storytellers.spec.ts`

## Phase 9: Reveal and next game (User Story 7, P2)

**Independent test**: Reveal, cancel, reveal everything, finish and start again with the same people.

- [X] T043 [P] [US7] Write failing tests for what each step shows to everyone, and for starting again, in `core/tests/reveal.rs`
- [X] T044 [US7] Show the reveal to everyone and start another game in `core/src/`, `app/src/session/` and `app/src/board/reveal.rs`
- [X] T045 [US7] Test the reveal and a second game in `e2e/tests/reveal.spec.ts`

## Phase 10: Spectators (User Stories 8 and 9, P3)

**Independent test**: Two spectators chat. One gets the board, and then loses it.

- [X] T046 [P] [US8] Write failing tests for who receives messages, the 5 minutes and limits, following `data-model.md` Spectator message, in `tests/chat.rs`
- [X] T047 [P] [US9] Write failing tests for asking, granting and withdrawing the board, following `data-model.md` Session.board access, in `core/tests/parts.rs`
- [X] T048 [US8] Keep and send messages in `src/sessions/chat.rs`, and show them in `app/src/session/chat.rs`
- [X] T049 [US9] Implement board access in `core/src/session/`, and a board that can't be changed in `app/src/board/`
- [X] T050 [US8] Test both in `e2e/tests/spectators.spec.ts`

## Phase 11: Finish

- [X] T051 [P] Pass accessibility checks and keyboard-only use as a player and spectator, in light and dark, on desktop and phone, in `e2e/tests/session-accessibility.spec.ts`
- [X] T052 [P] Check 100 votes with delayed connections (SC-004) in `tests/votes.rs`
- [X] T053 Update contracts/, data-model.md, quickstart.md and `SELF-HOSTING.md` to match what was built
- [X] T054 Run the quickstart in Chromium and WebKit, with its real waits and a restart during a vote

## Phase 12: Less about the code (added after trying it out)

- [X] T055 [US1] Remove locking (FR-004) from `core/src/session/`, `types/src/lib.rs`, `src/sessions/live.rs` and `app/src/board/about.rs`, and put copying the link and changing the code beside the code

## Phase 13: Text in one pane (added after trying it out)

**Independent test**: A player writes to everyone, to the player beside them and to the storyteller, and each message reaches only those it is for.

- [X] T056 [P] [US8] Write failing tests for who receives which message, following `data-model.md` Message.channel, in `tests/chat.rs`, and for who sits beside whom in `core/tests/parts.rs`
- [X] T057 [US8] Keep whom a message is for (FR-052 to FR-057) in `migrations/20261222090000_texts/`, `src/sessions/chat.rs` and `src/sessions/live.rs`
- [X] T058 [US8] Show every conversation as a tab in a tray on the left (FR-052) in `app/src/board/chat.rs` and `trays.rs`
- [X] T059 [US8] Show a message passing between two seats (FR-055) in `app/src/board/circle.rs`
- [X] T060 [US8] Test text in `e2e/tests/text.spec.ts`

## Order

```text
Proofs, Foundations -> Join (US1) -> Characters (US2) -> Votes (US3)
                                  |-> Come back (US4)
                                  |-> Own screen (US5), after US2
                                  |-> Storytellers (US6)
                                  |-> Reveal (US7)
                                  `-> Spectators (US8, US9)
All stories -> Finish
```

## Working in Parallel

- **Proofs**: T001 and T002
- **Within a story**: the core tests beside the server tests
- **After US1**: the core work for US3, US4 and US6

## Strategy

1. **First useful version**: Phases 1 to 5. A group plays a whole game, with voice in another app.
2. **Dependable**: Phase 6.
3. **Complete**: Phases 7 to 10, in order.
