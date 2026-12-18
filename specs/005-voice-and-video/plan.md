# Implementation Plan: Voice and Video

**Branch**: `005-voice-and-video` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

## Summary

Let a group talk and see each other inside LOTS: in the main circle, at public locations and in private chats,
with secret chats between storytellers and players at night.

LOTS decides who is where and what they may send. LiveKit, a separate program beside LOTS, carries the sound and
pictures. The trial that the constitution requires is done, and its results are in [research.md](./research.md).

## Technical Context

**Language/Version**: Rust 1.100, edition 2024, and one small JavaScript adapter

**Primary Dependencies**: LiveKit server 1.14; its browser library `livekit-client` 2.26, bundled with esbuild. Both
are Apache 2.0 except esbuild, which is MIT and used only when building. LOTS calls LiveKit's server itself, with a few
small requests, so it needs no library for that

**Storage**: PostgreSQL: who is where, in the session's state. Sound and pictures are never stored

**Testing**: `cargo test` with proptest for the core; server tests with a recorder in place of LiveKit; Playwright with
a real LiveKit, in Chromium on the computer, and by hand in Firefox and WebKit in a container

**Target Platform**: As in feature 003, plus LiveKit in its own container. Microphones need HTTPS outside development

**Project Type**: Web application

**Performance Goals**: A voice arrives within 300 ms, and a new conversation is heard within 2 seconds

**Constraints**: Nobody outside a night chat may be able to tell that it happens, even from raw network data. The game
never waits for LiveKit

**Scale/Scope**: 20 players, 3 storytellers and 50 spectators in one conversation, with 12 cameras

## Constitution Check

Checked against constitution 1.0.1.

| Principle | Before research | After design |
|---|---|---|
| I. No third-party content | Pass | Pass. Location names, sounds and look are our own. Licences of the new libraries are checked |
| II. Hidden information | Open: could a night chat stay hidden? | Pass. Conversations are separate at the server. The trial's recording of a night chat becomes a permanent test |
| III. The storyteller decides | Pass | Pass. Storytellers can enter, mute and call back. They are warned before ending a night with a chat open |
| IV. Games are data | Pass | Pass. Nothing depends on a character or pack |
| V. Sessions are independent | Pass | Pass. Each session has its own conversations and its own line of orders. LiveKit can grow to several servers by itself |
| VI. Core rules tested first | Pass | Pass. Moving, requests, following and permissions are in `lots-core`, without sound |
| VII. Start simple | Pass | Pass. LiveKit is a second service, as the constitution already decides. It is optional to run |

## Project Structure

### Documentation (this feature)

```text
specs/005-voice-and-video/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/voice.md
└── tasks.md
```

### Source Code (repository root)

```text
core/src/
├── talk/                 # Conversations, locations, requests, following, what each person may send
└── view/                 # Conversations in every view, night chats in two
src/voice/
├── mod.rs                # The interface, and each session's line of orders
└── livekit.rs            # The only Rust code that knows LiveKit
app/src/board/voice/         # Devices, conversations, cameras at seats, requests
voice/                    # The JavaScript adapter, the gate and LiveKit's configuration
tests/                    # Orders, permissions, night views
e2e/tests/voice/          # Real LiveKit, and the night recording
```

**Structure Decision**: The layout from features 003 and 004. `voice/` is bundled into one file that LOTS serves.

## How It Works

1. On entering a session, a person is placed in the main circle. Their browser loads the voice file, gets a pass and
   listens.
2. Every move is a command to the session's task. The core checks it and works out who is where and what they may send.
   The task saves it, sends the views, and puts the differences in line as orders for LiveKit.
3. Passes only allow listening. LOTS allows sending once the browser has arrived, so an old pass is never enough to
   speak.
4. **Night begins**: cameras are stopped by the server, other conversations close and everyone connects to the main
   circle. Every browser turns on the gate.
5. **Night chat**: the two browsers open a second connection and send silence to the circle. LOTS gives LiveKit
   no order about the main circle.
6. **Night ends**: night chats close first. Then the day is announced and cameras may return.
7. If LiveKit stops, the line of orders waits and the session says that voice is missing. When it returns, LOTS opens the
   conversations again from the session's state and sends new passes.

## Changes to Earlier Features

| Feature | Change |
|---|---|
| 001 | The page's security policy allows connections to the voice server. A block, sign-out or deletion also ends voice |
| 002 | Starting a nomination or a night brings everyone back. Ending a night can give one more warning |
| 003 | Views gain conversations. The live connection gains the `voice` messages. Removing someone also removes them from LiveKit |
| Hosting | `compose.yaml` and `SELF-HOSTING.md` gain LiveKit: a second address with HTTPS, and ports 7881 (TCP) and 7882 (UDP) open to the internet |

## Build Order

Feature 003 comes first. Feature 004 is not needed.

1. LiveKit beside LOTS, the adapter inside the real page with its security policy, and a first conversation on real
   phones and in real Safari
2. Core: conversations, moving, requests, following and permissions, with the tests for leaks
3. The main circle: devices, speaking, cameras at seats, volume, recovery (US1)
4. Locations and chats by day, and coming back for nominations (US2)
5. Night: no cameras, the gate, night chats and the recording test (US3)
6. Storytellers' tools and spectators (US4, US5)
7. Following (US6)
8. A full rehearsal with a real group, with a night chat that the others try to spot

After step 5, a group can play a whole game without another app.

## Risks

| Risk | Response |
|---|---|
| The gate cuts off quiet speakers, or stays open in loud rooms | Set it during the microphone check, and try it with real people in step 5. The trial used artificial noise and a synthetic voice |
| iPhones treat microphones and background sound differently | Step 1 tries real phones before anything depends on them |
| The page's security policy blocks the voice file or the gate | Step 1. Both come from LOTS's own address |
| Someone's network blocks UDP | LiveKit falls back to TCP on port 7881. Very strict networks need its relay on port 443, which the hosting guide describes as optional |
| The server's connection is too slow | The server sends each person their own copy of everything, 120-150 Mbit/s in the trial's full session. A group of 12 with cameras needs roughly 20, by estimate. The guide says so, and cameras can be limited |
| An update to LiveKit starts telling others something new | Versions are fixed, and the night recording test runs on every update |

## Complexity Tracking

No violations.
