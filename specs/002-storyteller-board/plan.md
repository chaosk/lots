# Implementation Plan: Storyteller Board

**Branch**: `002-storyteller-board` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

## Summary

Build the storyteller's private board: create a session, choose a rules pack and a script in it, seat
players, assign characters, run nights and days, and reveal the result.

One Rust server keeps each open session in memory and saves its latest state after every change. A
Rust core library holds every rule and has no network or storage code. The browser app, also in Rust, shows the
view the server sends and sends commands back. Remote play later adds new kinds of viewer to
the same design.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024

**Primary Dependencies**: axum and tokio (server), diesel with diesel_async (database), serde
(JSON), Leptos built by cargo-leptos (web app)

**Storage**: PostgreSQL

**Testing**: `cargo test` with proptest for the core, server tests against a real PostgreSQL
database, Playwright for the main journeys in a browser

**Target Platform**: Linux container for the server; current Chrome, Firefox and Safari,
mainly on laptops and tablets

**Project Type**: Web application

**Performance Goals**: A board change appears within 200 ms on a normal home connection. A
saved game reopens within 1 second

**Constraints**: No confirmed change may be lost. Imported files are untrusted. The app needs a
connection to change a game, and shows a clear read-only state without one

**Scale/Scope**: One group at first, 5-20 seats per game. The design must allow many servers

## Constitution Check

Checked against constitution 1.0.0.

| Principle | Before research | After design |
|---|---|---|
| I. No third-party content | Pass | Pass. Fixtures and the example pack are invented. Validators are written from the documented field names; the publisher's schema file is not copied, because its repository has no detected licence |
| II. Hidden information | Pass | Pass. Views are built on the server for one viewer, and sent only when that view changes. Another account's sessions return "not found", for admins too. Only creating a session with a code that is in use says so, with a limit on tries. Every command is checked against the person's part in the game |
| III. The storyteller decides | Pass | Pass. Hints never change state. Warnings can always be overridden |
| IV. Games are data | Pass | Pass. Character types, counts, sizes, vote requirements and extra night steps live in the pack. A test searches the core for built-in character type or character IDs |
| V. Sessions are independent | Pass | Pass. One task owns each session, and the database rejects a second writer |
| VI. Core rules tested first | Pass | Pass. All rules are in `lots-core`, tested through commands and views |
| VII. Start simple | Pass | Pass. One server program, using the crates set up by feature 001 plus `lots-core` |

## Project Structure

### Documentation (this feature)

```text
specs/002-storyteller-board/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── rules-pack.md
│   ├── rules-pack.schema.json
│   ├── rules-pack.example.json
│   ├── script.md
│   └── api.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
core/                     # lots-core. Rules only: no network, storage, clock or randomness
├── src/
│   ├── content/          # Parse, validate and combine rules packs and scripts
│   ├── game/             # Commands, state, votes, night order
│   └── view.rs           # What one viewer may see
└── tests/
types/                    # Messages shared by server and browser
src/sessions/                # Open sessions, saving, HTTP and WebSocket
app/src/pages/            # Front page with sessions, the session and the library
app/src/board/            # Circle, files, night, day and reveal
migrations/
tests/
content/example/          # Original example rules pack and script
e2e/
```

**Structure Decision**: The layout from feature 001, plus `core`. The browser and server share the
same types. Only the server decides outcomes. The board is drawn only in the browser, because
rendering live game state on the server adds nothing and risks mismatches.

## How It Works

1. The browser sends a command, such as "close this vote", with a unique command ID.
2. The task that owns the session checks that the sender is still signed in and that their part in
   the game allows the command. It then passes the command to the core, along with the time and any
   random numbers it needs.
3. The core returns the new game state, a rejection, or warnings the storyteller can override.
4. The server saves the new state. Only then does it replace the one in memory and confirm the
   command.
5. The server rebuilds each connected viewer's view and sends it if it changed.

Step 5 is what keeps later hidden changes silent. A player whose view is the same as before
receives nothing.

## Sessions and Their Files

- A session is a row with a code, an owner and a game. It may have no files yet. The core treats a
  game without files as one with no character types and no characters, where only the circle and the timer
  work.
- Choosing other files starts a new game in the same row, with the same seats and names.
- The last files someone chose are remembered beside their library, because sessions are soon
  deleted. A new session starts with them. Deleting either file forgets the choice.
- The browser picks the random code, so that people see it before they create the session. The
  database decides whether a code is free, in the same step that takes it.

## Who Can Do What

- A game records who takes part and as what. In this feature that is one storyteller, the session's owner.
- A session is found by its code and its owner together, so someone else's code and an unused one
  take the same path and get the same answer.
- The core decides which commands each part allows, so tests cover every command. The server
  supplies who is asking and never trusts the browser's word for it.
- Signing out a device, blocking or deleting an account tells every server through PostgreSQL
  `LISTEN/NOTIFY`, which closes that person's connections. Checking the device with each command
  covers a missed notice, and a check every few seconds closes idle boards.

## How Later Features Fit

| Feature | What it adds | What stays the same |
|---|---|---|
| 003 Remote play | Joining at the session's address, player and spectator parts with their own views and commands, live vote pointer, occupants for seats | Sessions, their codes, commands, views, stable seat IDs |
| 004 Night communication | Messages with named recipients | Views decide who receives them |
| 005 Voice and video | A media adapter that follows conversation events | Core has no media code |
| 006 Neighbour text | Uses circle order from the game state | Seats and views |
| 007 Traits | More handlers for `special` entries already kept from import | Pack and script formats |

## Build Order

Feature 001 (accounts) comes first. It sets up the workspace, database, server and browser shell.

1. Content: packs, scripts, validation, example files
2. Core game: seats, dealing, phases, night order, votes, reveal
3. Server: sessions, storage, one task per session, API
4. Browser: creating a session, choosing files in it, circle, night, day, reveal
5. Recovery, accessibility and full rehearsal

## Risks

| Risk | Response |
|---|---|
| Dragging seats in Leptos is awkward, especially by touch | Build the circle first, as a small prototype, before the other screens |
| The Rust browser app proves too slow to develop | Review after the circle prototype. The server API is plain JSON, so a TypeScript app could replace it |
| Voice and video need a JavaScript library | Separate prototype before feature 005 is planned |
| Saved games break when the format changes | Saved games carry a format version, and old examples stay in the tests |

## Complexity Tracking

No violations.
