# Feature Specification: Neighbour text

**Feature Branch**: `006-neighbour-text`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Feature 006, neighbour text, on top of 005 (voice and video). Source: docs/remote-play-notes.md and row 006 of docs/roadmap.md: private text between adjacent seats, with a public animation that shows others a word is being passed but not what. Directory specs/006-neighbour-text."

## Context

Feature 003 already lets players text each other privately, shows everyone a message passing between the two seats, lets storytellers read it, and removes messages after 5 minutes (003 FR-054 to FR-057). It lets a player write to any other player. This feature limits private text between players to the seats directly beside each other, as the remote-play notes describe. The owner decided this on 2026-12-19: always, not as a rules pack setting.

Everything else about text stays as 003 has it. Private voice chats from 005 are not changed: players can still ask anyone to talk in private.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pass a word to a neighbour (Priority: P1)

A player writes privately to the person on their left or on their right. Everyone sees the message travel between the two seats. Players further around the circle can't be written to privately.

**Why this priority**: It is the whole feature. It turns private text into a deliberate, visible move between neighbours instead of a hidden line to anyone.

**Independent Test**: Seat five players. As the third, check that text buttons show only on the second and fourth, that a message to the fourth arrives and is seen passing by everyone, and that the server refuses a message to the first.

**Acceptance Scenarios**:

1. **Given** a player in a circle of five, **When** they press [Enter], **Then** the text button shows on the two players beside them and on every storyteller, and on nobody else.
2. **Given** a player writes to a neighbour, **When** it is sent, **Then** only the two and the storytellers receive it, and everyone else sees a message pass between the two seats, as in 003.
3. **Given** a player tries to write to someone who isn't beside them, **When** the message reaches the server, **Then** it is refused, and nobody, the other person included, receives it or any sign of it.
4. **Given** the player beside someone is dead, **When** they look for whom they can write to, **Then** the dead player is still their neighbour. Dead players are not skipped.
5. **Given** the seat beside a player is empty, **When** they look for whom they can write to, **Then** their neighbour on that side is the nearest seat with someone in it.
6. **Given** a player is the first seat of the circle, **When** they look for whom they can write to, **Then** the last seat is their neighbour, as the circle has no ends.

---

### User Story 2 - Neighbours change when seats change (Priority: P2)

The storyteller moves, swaps or shuffles seats, or someone sits down or leaves. Who can write to whom follows the new circle at once.

**Why this priority**: Without it, a moved player could go on texting their old neighbour, which breaks the rule of the feature.

**Independent Test**: Let two neighbours exchange a message, then swap one of them across the circle. Check that they can no longer write to each other, that their earlier messages stay until they expire, and that each can write to their new neighbours.

**Acceptance Scenarios**:

1. **Given** two players who were neighbours, **When** a seat change puts them apart, **Then** neither can send the other another message, and the text buttons show on their new neighbours instead.
2. **Given** a conversation with someone who is no longer a neighbour, **When** the player opens it, **Then** the earlier messages are still there until they disappear after 5 minutes, and the app says they can only write to the players beside them.
3. **Given** someone sits down in an empty seat between two players, **When** the seat is theirs, **Then** they are the neighbour of both, and those two are no longer each other's neighbours.

---

### Edge Cases

- **Two players only**: the other player is the neighbour on both sides.
- **A player alone in the circle**: they have no neighbour, and can still write to storytellers and to everyone.
- **Travellers**: they sit in the circle and are neighbours like anyone else.
- **Writing to storytellers and to everyone**: not limited by seats, as in 003.
- **A message sent just as seats change**: the server checks the seats as they are when it handles the message. If the two are no longer neighbours, the message is refused.
- **Spectators**: unchanged. They have their own chat and can't write to players.
- **Storytellers' view**: unchanged. They read every conversation between players, current and earlier neighbours alike, for the whole game.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A player MUST be able to write privately only to the players directly beside them in the circle, by day and by night. This replaces "to anyone else who plays" in 003 FR-054.
- **FR-002**: A player's neighbours MUST be the nearest seat with someone in it on each side, going around the circle. Empty seats are skipped, dead players are not.
- **FR-003**: The server MUST refuse a private message from a player to anyone who isn't their neighbour when the message arrives. Nobody else MUST receive it or any sign of it, the passing animation included.
- **FR-004**: [Enter] MUST show the text button only on a player's neighbours and on storytellers. The voice chat button from 005 stays on everyone who plays.
- **FR-005**: Neighbours MUST follow every change to the seats at once: moving, swapping, shuffling, removing, sitting down and leaving.
- **FR-006**: A conversation with someone who is no longer a neighbour MUST keep its messages until they disappear under 003 FR-057. The player MUST NOT be able to write there, and MUST be told that they can write only to the players beside them.
- **FR-007**: Everything else from 003 FR-052 to FR-057 MUST stay as it is: the passing animation for everyone, storytellers reading every conversation, writing to the storyteller and to everyone, the 5-minute limit, plain text and the limits on length and rate.

### Key Entities

- **Neighbour**: for a seated player, the nearest occupied seat on each side of the circle. It isn't stored. It follows from the seats as they are.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a game of 5 to 20 players, every player can write to exactly their neighbours, two people, or one person when only two players are seated, and to no other player.
- **SC-002**: None of the messages sent to a player who isn't a neighbour reaches anyone, in tests covering every kind of viewer.
- **SC-003**: After any seat change, the text buttons and what the server accepts match the new circle within one second.
- **SC-004**: A player can find whom they can text and send a message to a neighbour in under 10 seconds.

## Assumptions

- The owner decided that the limit always applies. It isn't a rules pack or script setting.
- Empty seats are skipped when finding a neighbour, because nobody sits there to read the message.
- Storytellers aren't in the circle, so they aren't neighbours. Players can write to them anyway (003 FR-056).
- Private voice chats from 005 aren't limited. The owner asked only about text.
- Old messages between players who are no longer neighbours stay visible until they expire, as with any other message.
