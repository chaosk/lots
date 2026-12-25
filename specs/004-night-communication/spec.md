# Feature Specification: Night Communication

**Feature Branch**: `004-night-communication`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Night communication: private messages between storytellers and players at night, made of building blocks, with replies, message history and sending a board copy."

The behaviour comes from the owner's description in [remote-play-notes.md](../../docs/remote-play-notes.md). It replaces the hand signals used at a physical table.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tell a player something at night (Priority: P1)

The storyteller opens a player's window from their token, builds a message from blocks and sends it. The player has it on the screen at once.

**Why this priority**: Without it, storytellers need another app to pass on what players learn at night.

**Independent Test**: At night, send one player a message with a phrase, a number and a character, and check what everyone in the session receives.

**Acceptance Scenarios**:

1. **Given** it is night, **When** the storyteller writes to a player, **Then** they can combine these blocks in any order: a phrase from a preset, their own text, good or evil, yes or no, an acknowledgement, a number, players and characters.
2. **Given** a message being written, **When** the storyteller presses a button, **Then** its part is added at the end. Pressing a part in the message takes it out, and the bin takes out all of them. Parts look as they will for the player.
3. **Given** a message is sent, **When** it reaches the player, **Then** it is on their screen at once, with the ways to answer.
4. **Given** a message is sent, **When** other players and spectators look at their screens, **Then** nothing has been sent to them and nothing has changed.
5. **Given** a message names a character or side, **When** the player reads it, **Then** nothing changes on their own screen or on the board.
6. **Given** it is not night, **When** the storyteller looks for a way to write to a player, **Then** sending is not available.
7. **Given** a part that is a player, **When** the storyteller adds it, **Then** they press that player's token on the circle itself. A character is chosen from a grid by character type.

---

### User Story 2 - Reply to the storyteller (Priority: P1)

The player answers a message, for example by choosing players.

**Why this priority**: Many night actions need a choice from the player.

**Independent Test**: Reply to one message with two players and to another with only an acknowledgement.

**Acceptance Scenarios**:

1. **Given** a message, **When** the player replies, **Then** they can use an acknowledgement, yes or no, players, characters or their own text, alone or together.
2. **Given** a question that asks for one kind of answer, **When** the player replies with another, **Then** the reply is sent, with no check that it fits.
3. **Given** a player has replied, **When** they change their mind before the night ends, **Then** they can send another reply, and storytellers see both in order.
4. **Given** a reply is sent, **When** it arrives, **Then** the player's token shows it to all storytellers: a thumb for an acknowledgement alone, or an open yellow eye for anything else until it has been read.
5. **Given** a reply is sent, **When** others look at their screens, **Then** no player or spectator has received any sign of it.
6. **Given** a player has received no messages, **When** they look for a way to write to the storyteller, **Then** there is none.

---

### User Story 3 - Use presets (Priority: P2)

The storyteller picks a preset that fills in the likely blocks, then adjusts it.

**Why this priority**: It makes nights much faster, but every message can be written without it.

**Independent Test**: Import a rules pack with three presets, send each, and change one before sending.

**Acceptance Scenarios**:

1. **Given** a rules pack with presets, **When** the storyteller starts a message, **Then** they can press one, and its blocks are added. What it leaves open is asked for, one after the other.
2. **Given** a character on the script with its own presets, **When** the storyteller starts a message, **Then** those are offered too, marked with the character.
3. **Given** a preset for characters not in play, **When** it is chosen, **Then** the recorded bluffs are filled in. One for the player's character fills in the character on the board.
4. **Given** a preset is filled in, **When** the storyteller changes, adds or removes any block, **Then** nothing stops them.
5. **Given** a rules pack without presets, **When** the storyteller writes a message, **Then** there are general ones that fit any game: using an ability, making a choice, characters that nobody has, who is on each evil character type, what the player is, what another player is, and which character chose them.
6. **Given** the night order, **When** the storyteller opens it, **Then** no message is opened, filled in or sent.

---

### User Story 4 - Write to several players (Priority: P2)

The storyteller sends one message to several players at once.

**Why this priority**: It saves time when a group learns the same thing, but separate messages work.

**Independent Test**: Send a message to three players and confirm that none can tell that others received it.

**Acceptance Scenarios**:

1. **Given** a message, **When** the storyteller picks several players, **Then** each receives it as if it were sent only to them.
2. **Given** several recipients, **When** they reply, **Then** each reply is separate, and no recipient learns of another's.
3. **Given** a message to several players, **When** the storyteller looks at it, **Then** they see in each recipient's window who else got it, and that recipient's replies.

---

### User Story 5 - Look back at messages (Priority: P2)

Players can reopen the night's messages. Storytellers can look back at the whole game.

**Why this priority**: Players forget details, and storytellers must stay consistent over many nights.

**Independent Test**: Send messages on two nights and compare what the player and storyteller can open in each phase.

**Acceptance Scenarios**:

1. **Given** a player closed a message, **When** they press the night messages button, **Then** they see all of that night's messages to them and their own replies.
2. **Given** the night ends, **When** a player looks for its messages, **Then** they are gone from their screen, whether read or not, and can no longer be answered.
3. **Given** any phase, **When** a storyteller opens a player's window, **Then** they see every message to them and their replies in this game, by night.
4. **Given** several storytellers, **When** one sends a message, **Then** the others see it and who sent it.
5. **Given** messages that someone hasn't opened, **When** the storyteller is about to end the night, **Then** the app says whose they are and lets them continue.

---

### User Story 6 - Show a copy of the board (Priority: P3)

The storyteller edits a copy of the board and sends it to a player whose character may see it.

**Why this priority**: Few characters need it, and the storyteller can describe the board in words instead.

**Independent Test**: Remove two reminder tokens and change one character in a copy, send it, then change the real board.

**Acceptance Scenarios**:

1. **Given** it is night and the player's character is marked as one that sees the board, **When** the storyteller starts a board copy, **Then** it begins as the board stands now, and changes to it never affect the board.
2. **Given** a copy, **When** the storyteller edits it, **Then** it is the same circle as on the board, with the same ways to change a character, a side, life and death and the reminder tokens.
3. **Given** a copy is ready, **When** the storyteller adds it to the message, **Then** they have seen exactly what the player will see. Nothing is sent until they send the message.
4. **Given** a copy was sent, **When** the board changes, **Then** the copy does not.
5. **Given** something was removed from a copy, **When** the player receives it, **Then** nothing in it shows what was removed or that anything was.
6. **Given** a player whose character isn't marked, **When** the storyteller writes to them, **Then** there is no way to add a copy, and they can't be added to a message that has one.

### Edge Cases

- **The recipient is disconnected**: they get the message on returning, if the night has not ended and they still have their seat.
- **Someone takes over the recipient's seat**: they receive none of the earlier person's messages or replies. The storyteller sees that the earlier person is gone.
- **An empty seat**: it cannot be chosen as a recipient.
- **A dead player or a traveller**: they can be written to and can reply like anyone else.
- **The storyteller goes back to the night** within the return window: that night's messages are available to their recipients again.
- **The night ends while a player is writing a reply**: it is not sent. The messages close by themselves.
- **A storyteller writes text at night** (feature 003): that is a conversation with its own rules. Night messages show characters and other blocks, say whether they were opened, and stay until the night ends.
- **A message was wrong**: it cannot be taken back, because the player may have read it. The storyteller sends another.
- **A spectator has access to the board** (feature 003): they can read all messages and replies, like the rest of the board, but cannot send any. Their reading does not count as opening.
- **Two storytellers write to the same player**: both messages arrive, in order.
- **A player becomes a storyteller**: they see the whole history, as they see the whole board.
- **A player's device would make a sound**: others in the voice call could hear it, so notifications are silent.
- **Markup in text**: it appears as ordinary characters.

## Requirements *(mandatory)*

### Functional Requirements

**Messages**

- **FR-001**: Storytellers MUST be able to send a message to one or more seated players at night, and only at night.
- **FR-002**: A message MUST be made of blocks in any order: a phrase from a preset, own text, good or evil, yes or no, acknowledgement, number, players, characters, or a board copy.
- **FR-003**: Storytellers MUST see exactly what the recipient will see before sending. Pressing a part MUST take it out. What isn't sent yet MUST stay with the player it is for until it is sent or thrown away.
- **FR-004**: A message MUST open by itself on the recipient's screen, and one that comes while they are away as soon as they return. That counts as opening it. It MUST be silent.
- **FR-005**: A message MUST only give information. It MUST NOT change the board, the player's own screen or the night order. A message with bluffs does not fill in the player's list for them ([003](../003-remote-sessions/spec.md), FR-048): the player does.
- **FR-006**: Recipients MUST NOT be told that a message had other recipients, or who sent it if there are several storytellers.
- **FR-007**: Storytellers MUST see whether each recipient has opened a message. During the night, the token of everyone who was sent one MUST have a mark: a crossed-out purple eye, a thumb once they have only acknowledged it, or an open eye for any other answer. The thumb and the open eye are gold until the storyteller has read the answer. Pressing the mark opens the player's window, which reads it, for that storyteller. The token's name MUST say the same in words.

**Replies**

- **FR-008**: Recipients MUST be able to reply to any message until the night ends, more than once, with an acknowledgement, yes or no, players, characters and own text. An acknowledgement alone MUST take one press.
- **FR-009**: The system MUST NOT judge whether a reply fits the message, or act on it.
- **FR-010**: Players MUST NOT be able to start one with a night message. They can write text to the storyteller (feature 003), and asking for a chat belongs to feature 005.

**Presets**

- **FR-011**: A rules pack MUST be able to define presets, each with a name and the blocks it fills in. A character MUST be able to define its own in the same way. A preset can have a colour and one of the pictures that LOTS draws. If a pack has none of its own, LOTS MUST offer general ones, with the names that the pack gives its evil character types.
- **FR-012**: A preset MUST be able to ask for values from the board: the recorded bluffs, the recipient's character or side, or the players of a side or character type. Anything else that it needs, such as a player and then a character, MUST be asked for in order. The storyteller sees and can change all of it before sending.
- **FR-013**: LOTS MUST NOT contain presets from other publishers. The example rules pack MUST have a few original ones.

**Who sees what**

- **FR-014**: A message and its replies MUST reach only its recipients, the storytellers and spectators who were given access to the board. Nobody else may receive any sign of them, including through timing, size or errors.
- **FR-015**: Players MUST be able to reopen the current night's messages to them. When the night ends, these MUST be removed from their screens and no longer sent.
- **FR-016**: Storytellers MUST be able to see all messages and replies of the current game at any time, with their night, sender, recipients and times.
- **FR-017**: A person's messages MUST stay with that person, not the seat.
- **FR-018**: Messages MUST be deleted when the session is deleted or a new game starts.

**Where it is**

- **FR-021**: Each player MUST have a window of their own, with what was said and the message being written. At night, "Wake" in the details of a player's token opens it, and so does the mark of FR-007. More recipients can be added at its top. While a player is chosen on the circle, the window MUST make way for it. Outside the night, and for spectators with access to the board, it only shows what was said.
- **FR-022**: Once a message was sent in a night, the phase button MUST NOT take the night back any more ([002](../002-storyteller-board/spec.md), FR-074).

**Board copy**

- **FR-019**: For a player whose character is marked as seeing the board (the special `grimoire` signal, see [scripts](../002-storyteller-board/contracts/script.md)), storytellers MUST be able to make a copy of the board, change it the way the board is changed, and send it as part of a message. It is the last of the ready messages, marked with a star. It MUST NOT be offered for anyone else, or for several players unless all of them are marked.
- **FR-020**: A sent copy MUST NOT change when the board does. It MUST contain nothing that was removed, and no sign of it. The player has only what was sent, never access to the board.

### Who can do what

| Action | Storyteller | Recipient | Other players | Spectators without board access |
|---|---|---|---|---|
| Send a message at night | Yes | No | No | No |
| Read a message | Always | Until that night ends | No | No |
| Reply | No | Until that night ends | No | No |
| Read replies | All | Their own, until that night ends | No | No |
| See the other recipients | Yes | No | No | No |
| Make and send a board copy | Yes | No | No | No |

### Key Entities

- **Message**: Blocks, its night, its sender, its recipients, when it was sent, and when each recipient opened it.
- **Block**: One piece of a message: a phrase, text, a side, yes or no, an acknowledgement, a number, players, characters or a board copy.
- **Reply**: Blocks from one recipient, in answer to one message.
- **Preset**: A named starting point for a message, from a rules pack or a character.
- **Board copy**: A fixed picture of the circle as the storyteller chose to show it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A storyteller sends a preset message to a player in under 10 seconds, and in no more than four taps when nothing needs changing.
- **SC-002**: A player answers a request to choose a player in under 10 seconds.
- **SC-003**: In recordings of full nights, people who are not recipients receive nothing when messages are sent, opened or answered.
- **SC-004**: A group plays every night of a full game without using another app for night information.
- **SC-005**: Messages reach connected players within half a second on a normal home connection.
- **SC-006**: Players can read and answer messages on a phone.

## Assumptions

- Remote sessions (003) come first. Messages go to people in seats, over the same connection.
- The 5-minute limit on text chats does not apply here. The owner described these messages as available until the night ends.
- Storytellers can see whether a message was opened, and players can reopen a message and send more replies. The owner confirmed both on 2026-12-16.
- Storytellers see each other's sent messages, but not what another is still writing.
- Presets are an optional addition to the rules pack format. Packs without them keep working.
- Presets for replies come with traits (007).
- A message has at most 30 blocks, a preset at most 12, and a text block at most 500 characters. A game has at most 500 messages.
- On 2026-12-17 the plan was changed to fit what was built since: text in a tray (003), and a preset phrase being plain text. Sound for new messages is left out until someone asks for it. 
- On 2026-12-17 the owner replaced the tray with a window for each player, opened with "Wake", and asked for general presets, marks on the tokens, messages that open by themselves, and board copies only for characters that may see the board.
