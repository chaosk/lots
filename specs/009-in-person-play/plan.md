# Implementation Plan: In-person play

**Branch**: `009-in-person-play` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

A session can be created in person. The flag is kept twice, both set once at creation and never changed: in the `sessions` row, so the countdown queries can leave the session out, and in the saved `Session`, so the rules and the board know. The rest is the board of 002 with the remote parts hidden.

## Technical Context

As in [002](../002-storyteller-board/plan.md) and [003](../003-remote-sessions/plan.md). No new dependencies.

## Constitution Check

- **I. No third-party content**: nothing new ships. Files come from the storyteller, as before.
- **II. Hidden information stays hidden**: only the owner can enter, and to anyone else the code answers as a wrong one (FR-002). The board is the storyteller's own, as in 002.
- **IV. Games are data**: the rules pack and script are read the same way. Traits that need players' screens don't apply, since no vote opens.
- **VII. Start simple**: one flag, and the board as it is.

## Design

- **Storage**: migration `20270103090000_in_person` adds `sessions.in_person boolean NOT NULL DEFAULT false`. `Session.in_person` is a `serde(default)` field, so saved sessions read as before and the format doesn't change.
- **Server**:
  - `POST /api/sessions` takes `"inPerson": true`. Such a session starts with no countdown.
  - The countdown never starts for it: not when its storyteller leaves, nor after a restart.
  - Entering refuses everyone but members, who are only its owner, as a wrong code.
  - Voice isn't offered in it.
  - `SessionSummary.in_person` lists it as such.
- **Core**: `Session::handle` refuses nominations, pointing votes, invitations and talk in it. `Board.in_person` tells the board.
- **Client**:
  - An "In person" choice when creating a session.
  - The session dialog says it is in person and hides the code, link and people.
  - No Text tray, raised hands, nominating, pointing or vote history.
  - Its ticket says it is kept until deleted.

## Testing

- `tests/in_person.rs`: kept for days, through a restart; entered by nobody else; votes refused; deaths and phases as in 002.
- `e2e/tests/in-person.spec.ts`: created from the front page, named seats, characters, the night order, a death by day, and none of the remote parts.
