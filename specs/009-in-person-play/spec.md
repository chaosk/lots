# Feature Specification: In-person play

**Feature Branch**: `009-in-person-play`

**Created**: 2026-12-27

**Status**: Draft

**Input**: User description: "new feature: offline play, a way to set up the circle with names, assign characters, show night day order, mainly as a tool for the storyteller"

## Context

The storyteller's board ([002](../002-storyteller-board/spec.md)) already sets up a circle with names, assigns characters, and shows the night order. It was made for remote play ([003](../003-remote-sessions/spec.md)): players enter by a code, votes are counted from hands they raise on their own screens, and a session is deleted 15 minutes after its storyteller leaves.

This feature gives the board to a storyteller running a game at a table, where the players have no screens. The owner decided on 2026-12-27:

- "Offline" means in person: only the storyteller uses LOTS, on a device that still reaches the server. Playing without a connection is out of scope.
- LOTS doesn't track votes in these games. They happen at the table, and the storyteller marks who dies.
- A game is kept until the storyteller deletes it.
- Showing players their characters on the storyteller's device stays postponed ([roadmap](../../docs/roadmap.md)).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Run a game at the table (Priority: P1)

A storyteller creates an in-person session, chooses files, writes the players' names into the circle, assigns characters, and runs the nights from the night order and the days by marking deaths.

**Why this priority**: It is the whole feature.

**Independent Test**: Create an in-person session with the example files, add eight named seats, assign characters at random, go to the first night and check the night order, then go to the day and mark a death. Check that nothing asks anyone to join, talk or vote.

**Acceptance Scenarios**:

1. **Given** the front page, **When** a member chooses to create a session in person, **Then** it opens as any new session does, and says it is in person.
2. **Given** an in-person session, **When** the storyteller adds seats and names them, **Then** each seat is a player's, with no one needing to sit in it, and characters can be assigned to them as in 002.
3. **Given** an in-person session, **When** the storyteller looks at the board, **Then** there is no code or link to share, no voice or text, no spectators, no raised hands, and no nominations or votes.
4. **Given** an in-person session by night, **When** the storyteller opens the night order, **Then** it is the night order of 002, for the characters in play.
5. **Given** an in-person session by day, **When** the storyteller marks a death, **Then** it is recorded at once, as in 002, and the day can end without a vote.

---

### User Story 2 - Come back to it later (Priority: P1)

The storyteller closes their laptop between days, or the game runs over an evening. The session waits for them.

**Why this priority**: A game at a table can't be lost because a page was closed.

**Independent Test**: Create an in-person session, close it, wait longer than 15 minutes and restart the server, then reopen it from the front page.

**Acceptance Scenarios**:

1. **Given** an in-person session, **When** its storyteller has been gone for any time, or the server restarts, **Then** it is kept, and nothing counts down.
2. **Given** an in-person session, **When** the storyteller lists their sessions, **Then** it says that it is in person and kept until they delete it.
3. **Given** an in-person session, **When** its storyteller deletes it, **Then** it is gone, as any session.

---

### Edge Cases

- **Someone else has the code**: it opens nothing for them, as a wrong code doesn't (003 FR-005).
- **The three-session limit** (002): in-person sessions count towards it.
- **Changing whether a session is in person**: not possible. A storyteller who wants the other kind creates another session.
- **Traits that need players' screens** (007), such as secret or pointing votes: they don't apply, since no votes are run.
- **Several storytellers**: not in person. Only the session's owner uses it.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A member MUST be able to create a session in person. Whether a session is in person MUST NOT change after it is created.
- **FR-002**: Nobody but its owner MUST be able to enter an in-person session. To anyone else its code MUST answer as a wrong code does.
- **FR-003**: The board of an in-person session MUST NOT show the session's code or link, voice, text, people's presence, spectators, raised hands, nominations, votes or the vote history.
- **FR-004**: In an in-person session, nominations MUST be refused, so no vote can be opened.
- **FR-005**: Everything else of the board MUST work as in 002: files, seats with names, characters, bluffs, mutators, reminder tokens, night order, deaths and returns, the timer, ending the game and the final reveal.
- **FR-006**: An in-person session MUST NOT be deleted while its storyteller is away, nor after a restart. It MUST be kept until its owner deletes it, or their account is deleted.
- **FR-007**: The list of sessions MUST say which are in person, and that they are kept until deleted.

### Key Entities

- **Session**: as in 002 and 003, and now in person or not.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A storyteller can go from the front page to an in-person game with eight named players and assigned characters without leaving the session page.
- **SC-002**: An in-person session reopened after a day has everything it had.
- **SC-003**: No in-person session is ever shown to, or entered by, anyone but its owner.

## Assumptions

- The device stays online, as for any session.
- An in-person game uses the same files and rules as a remote one.
