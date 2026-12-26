# Implementation Plan: Remote Sessions

**Branch**: `003-remote-sessions` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

## Summary

Let a group play together: join by code or link, sit down, see their own characters, vote live, reconnect, keep
private notes, share the storytelling, watch the reveal and play again.

Feature 002 already keeps each game on the server and sends each person a view. This feature turns a
saved game into a session with people in it, adds player and spectator views, and adds votes that
run on a clock.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024

**Primary Dependencies**: As in features 001 and 002. Nothing new is planned

**Storage**: PostgreSQL

**Testing**: `cargo test` with proptest for the core; server tests that record everything sent on real
connections; Playwright with several browsers at once, in Chromium, Firefox and WebKit

**Target Platform**: Linux container for the server; current Chrome, Firefox and Safari. Storytellers
mainly on laptops and tablets, players also on phones

**Project Type**: Web application

**Performance Goals**: A public change reaches every screen within 500 ms on a normal home connection.
A reloaded page is back in its seat within 3 seconds

**Constraints**: No hidden information may leave the server, directly or by a side effect. No confirmed
change may be lost. One slow connection must not delay a session

**Scale/Scope**: Up to 20 players, 50 spectators and several storytellers per session. One server at first

## Constitution Check

Checked against constitution 1.0.0.

| Principle | Before research | After design |
|---|---|---|
| I. No third-party content | Pass | Pass. Behaviour comes from the owner's description. Look, sounds and wording are our own. LOTS does not fetch or store character pictures |
| II. Hidden information | Pass | Pass. Player and spectator views have no fields for hidden state. Tests compare views of games that differ only in hidden state, and record real connections. Side channels are covered in research.md |
| III. The storyteller decides | Pass | Pass. Nothing follows from a vote by itself. Any vote can be corrected |
| IV. Games are data | Pass | Pass. Vote shares and traveller character types come from the pack. Nothing here names a character or character type |
| V. Sessions are independent | Pass | Pass. One task owns each session. Connections and sessions share only account notices |
| VI. Core rules tested first | Pass | Pass. Parts, permissions, seats, screens and votes are in `lots-core`, with time passed in |
| VII. Start simple | Pass | Pass. No new service or dependency |

## Project Structure

### Documentation (this feature)

```text
specs/003-remote-sessions/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/sessions.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
core/src/
├── session/                 # People, parts, permissions, seats, screens, next game
├── game/live_vote.rs     # Order, schedule, hands and locks
└── view/                 # public.rs, player.rs, spectator.rs, board.rs
src/sessions/                # Grows out of src/games: joining, connections, who is here, chat
app/src/pages/            # session.rs, and entering by code in home.rs
app/src/board/            # The circle for everyone. New: seen.rs (who sees what), pointer.rs,
                          # clock.rs, own.rs (a player's notes), chat.rs, notices.rs, out.rs
migrations/
tests/                    # Recorded connections, permissions, restarts
e2e/tests/
```

**Structure Decision**: The layout from features 001 and 002. The circle is one component used by the
board, players and spectators, given different views. So the screens for players and spectators are in
`app/src/board/` too. A separate `app/src/session/` was planned, but would have repeated most of it.

## How It Works

1. Someone opens the session's address, or types its code, and enters. The session's task adds them as a spectator and saves.
2. Their browser opens a live connection, loads the script and all its pictures, and gets a view.
3. Each command goes to the session's task. It first locks any votes whose time has passed, then
   checks the sender's device and part, then runs the command in the core, and saves.
4. The task builds the public view once, then each player's and the board's. It sends a view only to
   connections where the result differs from the last one sent.
5. The task also wakes by itself when a vote choice locks or a seat can be taken over.
6. A session is deleted 15 minutes after its last storyteller disconnects. A regular sweep catches
   sessions that no task has in memory, such as after a restart.

## Changes to Earlier Features

| Feature | Change | When |
|---|---|---|
| 001 | Email sign-in remembers where to return to | With this feature |
| 002 | A saved game keeps its ID when its files change | Already in the 002 documents |
| 002 | Views are numbered per connection, not by saved version | Already in the 002 documents |

## Build Order

Features 001 and 002 come first.

1. Two early proofs: pictures load only once in three browsers, and the pointer agrees across delayed
   connections
2. Core: parts, permissions, views, and the tests that compare hidden state
3. Joining, seats, reconnecting and takeover
4. Player and spectator screens, sending out characters
5. Live votes
6. Private notes, several storytellers
7. Reveal for everyone, next game, spectator chat, board access for spectators
8. Full rehearsal with a real group

After step 5, a group can play a whole game with voice in another app.

## Risks

| Risk | Response |
|---|---|
| Something hidden leaks | Separate view types, comparison tests, and recorded connections in every server test |
| A browser asks for a picture again when showing it | Proven first. If it fails, players see plain tokens until a safe way is found |
| Players with slow connections lose votes at the last moment | Test with delayed connections. If needed, allow a short grace period before the lock |
| The circle does not fit 20 seats on a phone | Try it in step 4, with a list as the fallback |
| Saving the whole session on each note is slow | Measure in the rehearsal. Screens could move to their own rows |

## Complexity Tracking

No violations.
