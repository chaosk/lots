# Tasks: Voice and Video

**Input**: [plan.md](./plan.md), [spec.md](./spec.md), [data-model.md](./data-model.md),
[contracts/voice.md](./contracts/voice.md), [research.md](./research.md)

Tests come first, as the constitution asks. `[P]` tasks touch different files and can run in parallel.

## Phase 1: Setup

- [X] T001 Run LiveKit beside LOTS in development: `compose.yaml`, `voice/livekit.yaml`, `scripts/dev` and `.env.example`
- [X] T002 [P] Bundle the adapter and the gate with esbuild in `voice/`, and serve the result from LOTS's own address
- [X] T003 [P] Read the settings of `contracts/voice.md`, all or none of them, in `src/config.rs`

## Phase 2: Foundation, which every story needs

- [X] T004 Write failing tests for "Who can do what" by day, at night and during a nomination, in `core/tests/talk.rs`
- [X] T005 Add the commands, refusals and the warning of `contracts/voice.md` in `core/src/command.rs` and `core/src/part.rs`
- [X] T006 Implement conversations, locations, requests, following and muting, following `data-model.md`, in `core/src/talk/`
- [X] T007 Put conversations in every view, and night chats only where they may be, in `core/src/view/`
- [X] T008 Work out what each person may send in each conversation, in `core/src/talk/rooms.rs`
- [X] T009 Add night chats and night requests to the generated sessions that compare everyone else's views and rooms, in `core/tests/secrets.rs`
- [X] T010 Talk to LiveKit: passes and orders, in `src/voice/livekit.rs`, with the recorder for tests beside it
- [X] T011 Keep LiveKit in step with the session, with retries, in `src/voice/mod.rs` and `src/sessions/live.rs`
- [X] T012 Test orders, permissions and passes with the recorder in `tests/voice.rs`

## Phase 3: The main circle (User Story 1, P1)

**Independent test**: Several browsers in a session hear and see each other, with a real LiveKit.

- [X] T013 [US1] Drive the adapter from Rust: connect, arrive, recover, and move to the page used last, in `app/src/board/voice/`
- [X] T014 [US1] Choose and check the microphone and camera before others hear or see them, in `app/src/board/voice/devices.rs`
- [X] T015 [US1] Show who speaks, cameras at seats (FR-025), everyone's volume, and that voice is missing, in `app/src/board/`
- [X] T016 [US1] Test it with a real LiveKit in `e2e/tests/voice/circle.spec.ts`

## Phase 4: Split off by day (User Story 2, P1)

**Independent test**: A private chat and a location at once, and nobody hears the other.

- [X] T017 [US2] List places and chats, go, invite, ask to join and answer, in a tray and on the circle, in `app/src/board/voice/`
- [X] T018 [US2] Test moving and separation in `e2e/tests/voice/moving.spec.ts`

## Phase 5: Night (User Story 3, P1)

**Independent test**: Record everything two other players receive during a night chat.

- [X] T019 [US3] End night chats before the day is announced, in `src/sessions/live.rs`, with a test in `tests/voice.rs`
- [X] T020 [US3] The gate, the second connection and night chats in `app/src/board/voice/`
- [X] T021 [US3] Record a night as others receive it, in `e2e/tests/voice/night.spec.ts`

## Phase 6: Storytellers and spectators (User Stories 4 and 5, P2)

- [X] T022 [US4] Visit, call everyone back, change locations and mute, in `app/src/board/voice/`
- [X] T023 [US5] Listen as a spectator, shown as one eye, in `app/src/board/voice/`
- [X] T024 [US4] [US5] Test both in `e2e/tests/voice/tellers.spec.ts`

## Phase 7: Following (User Story 6, P3)

- [X] T025 [US6] Follow a player, stop, and be told when it ends, in `app/src/board/voice/`, with a test in `e2e/tests/voice/moving.spec.ts`

## Phase 8: Finish

- [X] T026 Pass accessibility checks and keyboard-only use, in light and dark, on desktop and phone
- [X] T027 LiveKit in `Dockerfile` and `SELF-HOSTING.md`, with ports, addresses and how much a server sends
- [X] T028 Update the roadmap, the shortcuts and trays of 002, and `quickstart.md`
- [ ] T029 Run `scripts/check`
- [ ] T030 Try real iPhones, Android phones and Safari
- [ ] T031 Rehearse with a real group, with a night chat that the others try to spot
