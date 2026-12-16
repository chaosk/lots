<!--
Sync Impact Report
- Version change: template -> 0.1.0 (initial draft, not yet ratified)
- Principles added: I-VII
- Sections added: Technical Direction, Development Workflow, Governance
- Deferred: TODO(RATIFICATION_DATE) - set, and bump to 1.0.0, when the owner approves
-->
# LOTS Constitution

LOTS (Legally-distinct Open-source Town Square) is a storyteller-run virtual table for
social deduction games. It supplies the mechanics. Groups supply the content.

## Core Principles

### I. No Third-Party Content (NON-NEGOTIABLE)

- The repository and product MUST NOT contain another publisher's role names, ability
  text, scripts, art, audio, logos or rulebook wording. This includes tests, fixtures,
  screenshots and placeholders.
- Behaviour MUST be specified from public documentation and first-hand play. Contributors
  MUST NOT decompile, or copy code from, proprietary apps.
- The visual design, layout and vocabulary MUST be our own.
- Game-specific data, such as team names, setup numbers and role libraries, MUST come from
  a rules pack supplied by the storyteller. Any pack shipped with LOTS MUST be original.
- Code and assets from other projects MUST NOT be added without a licence check.
- Planning documents MAY name other products where needed to state a fact.

**Why**: Functionality can be matched. Expression and branding cannot be borrowed.

### II. Hidden Information Stays Hidden (NON-NEGOTIABLE)

- A client MUST receive only what its user may see at that moment. Hiding data in the
  interface does not count.
- A storyteller's change to hidden state MUST NOT reach a player, or hint that anything changed,
  unless the storyteller chooses to send it.
- Indirect leaks MUST be considered too: image requests, message timing and size, error
  messages, logs and media-room membership.
- Deliberate public signals, such as showing that two players exchanged a message, MUST be
  written in the feature's spec.
- Every feature that touches hidden state MUST have tests asserting what each kind of
  viewer receives.

**Why**: One leak ruins a game, and players cannot detect it.

### III. The Storyteller Decides

- The app MUST NOT interpret ability text. It tracks state, runs procedures and warns.
- Rule outcomes, such as vote results, MUST be offered to the storyteller as hints. The app MUST
  NOT apply them by itself.
- The storyteller MUST be able to correct any game state. A general undo is not required.
- Special features MUST be reusable traits, switched on by explicit data in a rules pack or
  script, and never by a role's name.
- A game MAY have several storytellers. They share the same view and powers.

**Why**: This keeps the product content-neutral and supports roles nobody has invented yet.

### IV. Games Are Data

- Adding a new game SHOULD need only a rules pack and scripts, not a code change.
- The product MUST supply general mechanics: seats, hidden roles, phases, votes, markers,
  night steps, conversations and traits. What differs between games belongs in the pack.
- When a game needs something new, it MUST be added as a reusable trait or pack setting,
  not as a special case for that game.
- Rules packs hold settings, not program code.

**Why**: The main goal is to make it easy to put new game rules into the same app.

### V. Rooms Are Independent

- Each game room MUST have one authoritative owner of its state and share no mutable
  in-memory state with other rooms.
- Game changes MUST be recorded as an ordered history that can rebuild the room.
- Features MUST NOT assume that all rooms live on one server.
- Accounts, content ownership and room membership MUST use stable IDs, so moderation,
  quotas and blocking can be added later.

**Why**: v1 serves one group. Growth should mean more servers, not a redesign.

### VI. Core Rules Are Tested First

- Game rules MUST live in a core library with no network, storage or interface code.
- Rule changes MUST start with a failing test against that library's public interface.
- Tests MUST check behaviour, not internal structure.

### VII. Start Simple

- Prefer one deployable service until measurements justify splitting it.
- Public-service features wait until they are needed, provided Principle V is kept.

## Technical Direction

- The server, core rules and shared message types are written in Rust.
- The browser interface is also planned in Rust. Voice and video need a thin JavaScript
  adapter, because the chosen media platform has no supported Rust SDK for browsers.
  A prototype MUST prove this approach before the voice and video feature is planned.
- Voice and video use LiveKit, self-hosted first. The rest of the system MUST reach it
  through a narrow interface, so hosted LiveKit remains an option.
- Imported files are untrusted input: validate them, limit their size and never render
  their text as markup.

## Development Workflow

- Each feature goes through specify, clarify, plan, tasks and implement, in that order.
- Each plan MUST state how it meets Principles I, II and IV.
- Each feature MUST be usable on its own when it ships.

## Governance

- This document overrides other project practices.
- Amendments need the owner's approval, a stated reason and a version bump: MAJOR for
  removing or redefining a principle, MINOR for additions, PATCH for wording.
- Reviews MUST check compliance. Exceptions MUST be written down in the feature's plan.

**Version**: 0.1.0 | **Ratified**: TODO(RATIFICATION_DATE): pending owner approval | **Last Amended**: 2026-12-16
