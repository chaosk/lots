# Feature Specification: Remote Sessions

**Feature Branch**: `003-remote-sessions`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Remote sessions, on top of the storyteller board: joining by link, player screens they can edit, live votes, timers, reconnects, seat takeover, several storytellers, spectator chat, final reveal, and who can do what."

The behaviour comes from the owner's description in [remote-play-notes.md](../../docs/remote-play-notes.md).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Join a game by link (Priority: P1)

The storyteller shares a link. People open it, watch as spectators and sit down in empty seats.

**Why this priority**: Nothing else works until people can get into the same game.

**Independent Test**: Share a link with four people, one of them without an account, and seat three of them.

**Acceptance Scenarios**:

1. **Given** a session, **When** the storyteller wants others to join, **Then** they can copy its link, which is the session's address and contains its code. People can also type the code on the front page.
2. **Given** someone signed in, **When** they open the link, **Then** they enter as a spectator and see the circle, the script and all public information.
3. **Given** someone signed out or without an account, **When** they open the link, **Then** they learn nothing about the game until they have signed in and chosen a name, and are then taken to it.
4. **Given** a spectator and an empty seat, **When** they choose the seat, **Then** they sit down at once without approval, and everyone sees their name there.
5. **Given** two spectators choose the same seat at the same moment, **When** both requests arrive, **Then** one sits down and the other is told that the seat is taken.
6. **Given** a player, **When** they leave their seat, **Then** they become a spectator and the seat is empty.
7. **Given** the storyteller changes the session code, **When** someone new uses the old one, **Then** it looks the same as a code that never existed, and people already in the game stay.
8. **Given** the storyteller removes someone, **When** that person opens the link again, **Then** they cannot enter unless the storyteller lets them back in.

---

### User Story 2 - See your character and the public game (Priority: P1)

Assigning characters sends each player theirs. From then on players see public changes as they happen, and nothing about hidden ones.

**Why this priority**: Hidden characters are the game. Showing too much, even by accident, ruins it.

**Independent Test**: Record everything sent to a player and a spectator during a full rehearsal, and confirm that only permitted information appears.

**Acceptance Scenarios**:

1. **Given** characters are not assigned yet, **When** a player looks at their screen, **Then** it shows no character and nothing about the ones being chosen.
2. **Given** the characters are chosen, **When** the storyteller assigns them, **Then** every seated player sees only their own character, at the same time, without another step.
3. **Given** a player is disconnected but still has their seat, **When** characters are assigned, **Then** they see theirs on reconnecting.
4. **Given** characters have been sent, **When** the storyteller changes a seat's character or alignment, **Then** nothing is sent to that player or anyone else, including any sign of a change.
5. **Given** a death marked at night, **When** it has not been announced, **Then** nobody but the storytellers receives anything about it.
6. **Given** the storyteller announces a death, changes the phase, changes mutators or runs the timer, **When** it is saved, **Then** everyone sees it.
7. **Given** a traveller, **When** anyone looks at their seat, **Then** they see the traveller's character, and only storytellers see the alignment.
8. **Given** a player is made into a traveller during the game, **When** that player looks at their screen, **Then** they see a neutral traveller token and no alignment.

---

### User Story 3 - Vote live (Priority: P1)

A pointer moves around the circle, and each player decides whether to vote before it passes them.

**Why this priority**: Voting is the main thing players do together in the app.

**Independent Test**: Run a vote with eight players, one of them dead without a final vote and one disconnected, and compare the result with the choices made.

**Acceptance Scenarios**:

1. **Given** a nomination, **When** the storyteller starts the vote, **Then** everyone sees a countdown from 3 and then the pointer. The countdown is skipped if the storyteller has turned it off.
2. **Given** the pointer starts, **When** it moves, **Then** it goes clockwise in steps, resting on each player. The player clockwise of the nominee is first and the nominee is last.
3. **Given** a nomination is open and the pointer has not yet left a player, **When** they raise or lower their hand, even before the pointer starts, **Then** everyone sees the change.
4. **Given** the pointer leaves a player, **When** they try to change their choice, **Then** it is already locked, and their screen shows the choice that counted.
5. **Given** a dead player with no final vote left, **When** an execution vote runs, **Then** they cannot raise their hand, but a storyteller can still record a vote for them.
6. **Given** a vote is running, **When** a storyteller pauses, resumes, restarts or cancels it, **Then** everyone sees that at once. Restarting clears all choices, and cancelling uses no final votes.
7. **Given** the pointer has passed everyone, **When** the vote ends, **Then** everyone sees the voters, the total and the number needed.
8. **Given** a traveller is nominated, **When** the vote runs, **Then** it looks clearly different from an execution vote, every player can vote, and no final votes are used.
9. **Given** storytellers with different speed settings, **When** one of them runs a vote, **Then** that storyteller's speed is used for everyone.

---

### User Story 4 - Drop out and come back (Priority: P1)

People lose their connection, reload or change device without losing their place.

**Why this priority**: In a two-hour game with ten people, somebody will lose their connection.

**Independent Test**: Disconnect a player for two minutes and another for four, with a spectator taking the second seat.

**Acceptance Scenarios**:

1. **Given** a player loses their connection, **When** they return within 3 minutes, **Then** they have the same seat and screen, and see the game as it is now.
2. **Given** a player is disconnected, **When** others look at the circle, **Then** the seat is shown as disconnected.
3. **Given** a player has been away for 3 minutes, **When** a spectator chooses the seat, **Then** the spectator sits down.
4. **Given** someone takes over a seat, **When** they look at their screen, **Then** it is blank: no character, notes or reminder tokens from the earlier player, and no sign that they existed. Announced deaths and spent final votes stay with the seat.
5. **Given** a player returns after losing their seat and nobody has sat there since, **When** they sit down again, **Then** they get their own screen back.
6. **Given** a storyteller frees a seat, **When** it is done, **Then** the player becomes a spectator at once.
7. **Given** every storyteller is disconnected while a vote is running, **When** the last one drops, **Then** the vote pauses until a storyteller resumes it.

---

### User Story 5 - Keep your own screen (Priority: P2)

Players record what they believe about themselves and others. Nobody else sees it.

**Why this priority**: Players need notes to play well, but can manage on paper.

**Independent Test**: Change a player's own character and mark two other seats, then confirm that nobody else, including storytellers, receives any of it.

**Acceptance Scenarios**:

1. **Given** a player, **When** they change the character or alignment on their own screen, **Then** only their screen changes, and the storytellers' board does not.
2. **Given** another seat, **When** a player marks it with a suspected character or alignment, or a reminder token, **Then** only that player sees it.
3. **Given** a player adds a reminder token, **When** they choose it, **Then** they can pick one belonging to any character on the script, or write their own.
4. **Given** a storyteller moves, swaps, shuffles or removes seats, **When** players look at the circle, **Then** they see the change, and their private notes have moved with the seats.
5. **Given** a player opens the game on another device, **When** it loads, **Then** their notes are there.
6. **Given** a player whose own character is of a character type that sees bluffs, **When** they look at their screen, **Then** they have an empty list for bluffs, and can fill it in themselves with what they are told at night.

---

### User Story 6 - Share the storytelling (Priority: P2)

Several storytellers run one game from the same board.

**Why this priority**: Large groups and new storytellers benefit, but one is enough to play.

**Independent Test**: Invite a second storyteller, make changes from both boards at once, and let the first one step down.

**Acceptance Scenarios**:

1. **Given** someone in the game, **When** a storyteller invites them to become one and they accept, **Then** they see the full board and have the same powers. If they had a seat, they leave it.
2. **Given** two storytellers, **When** one changes the board, **Then** the other sees it at once, including reminder tokens and unannounced deaths.
3. **Given** two storytellers change the same thing at the same moment, **When** both changes arrive, **Then** they apply one after the other and both boards show the same result.
4. **Given** several storytellers, **When** one steps down, **Then** they become a spectator and receive only public information from then on.
5. **Given** only one storyteller, **When** they try to step down, **Then** they are asked to invite someone else first.

---

### User Story 7 - Finish together and play again (Priority: P2)

Everyone watches the final reveal, then the same group can start another game.

**Why this priority**: The reveal is a highlight of the game, and groups often play several in an evening.

**Independent Test**: Reveal some characters, cancel, reveal everything, finish, then start a second game with the same people.

**Acceptance Scenarios**:

1. **Given** the storyteller opens the reveal and picks the winning side, **When** it opens, **Then** everyone sees that it has begun, but only storytellers receive the winner.
2. **Given** the reveal is open, **When** the storyteller selects a seat, **Then** everyone sees that seat's true character from the board. Characters not yet shown are not sent.
3. **Given** the reveal is open, **When** the storyteller reveals the winner, **Then** everyone sees the winning side.
4. **Given** some characters have been shown, **When** the storyteller cancels, **Then** the game continues and the app stops showing them.
5. **Given** the reveal is finished, **When** anyone in the game looks at it, **Then** they are back at the circle, and see every player's character and the winning side. Players still have their own notes, but no guesses.
6. **Given** a finished game, **When** the storyteller starts another, **Then** people keep their places and the link still works, while characters, deaths, votes, reminder tokens and private notes are cleared for everyone.

---

### User Story 8 - Write to each other (Priority: P3)

Text messages are in one pane with a tab for each conversation: everyone, spectators, and one with each person there are messages with. Spectators talk to each other, and to storytellers, where players cannot see it. Players write to everyone, to each other, and to each storyteller, and storytellers to each other.

**Why this priority**: It makes watching more fun and allows a quiet word between neighbours, but groups can play without it.

**Independent Test**: Send messages as a spectator, then sit down and confirm that the chat is gone. As a player, write to another player and confirm that others see only that a message was passed.

**Acceptance Scenarios**:

1. **Given** a spectator, **When** they send a message, **Then** every spectator and storyteller sees it, and no player receives it or any sign of it.
2. **Given** a spectator sits down, **When** the seat is theirs, **Then** the chat closes and they receive nothing more from it.
3. **Given** a player leaves their seat, **When** they become a spectator, **Then** they can read and write in the chat.
4. **Given** a player writes to another player, wherever they sit, **When** the message is sent, **Then** only those two and the storytellers receive it, and everyone else only sees a message pass between the two seats.
5. **Given** a player presses [Enter], **When** the buttons for private chats show, **Then** they are on the token of everyone else who plays and of every storyteller, and nowhere else. The server refuses a message to anyone else.
6. **Given** a player writes to a storyteller, **When** there are several storytellers, **Then** only that one receives it and can answer. Storytellers write to each other the same way, one to one.

---

### User Story 9 - Watch the board as a spectator (Priority: P3)

Spectators see no characters. One can ask to see the board, and then watches the game as the storyteller sees it.

**Why this priority**: It makes watching much more interesting, but no game depends on it.

**Independent Test**: Grant one of two spectators access, compare what each receives, then withdraw it.

**Acceptance Scenarios**:

1. **Given** a spectator, **When** they look at the circle, **Then** they see no player's character or side, apart from the public characters of travellers.
2. **Given** a spectator, **When** they ask to see the board, **Then** only storytellers are told, and one can agree or decline.
3. **Given** a storyteller agrees, **When** the spectator looks at the game, **Then** they see everything on the board as it changes, and can change nothing.
4. **Given** a spectator with access, **When** a storyteller withdraws it, **Then** they receive only public information from then on.
5. **Given** a spectator has been given access in this game, **When** they try to sit down, **Then** they are told to wait for the next game, even if the access was withdrawn.
6. **Given** a new game starts, **When** spectators look at it, **Then** nobody has access until it is granted again.

### Edge Cases

- **A spectator who can see the board writes in the spectator chat**: the app reminds them that others there cannot see it.

- **A person has the game open in two places**: both show the same seat and screen. The player counts as connected while either is.
- **Someone already seated chooses another empty seat**: they must leave their seat first. The new one starts blank.
- **Characters are assigned while a seat is empty**: that seat's character stays on the board. When someone sits there, the storytellers are told, and one of them can send it. Once a seat's character has been sent, whoever takes the seat over is not sent it.
- **Characters are assigned again**: every seated player is sent their new one. If anyone has seen theirs, the storyteller must confirm first.
- **A player leaves or is replaced during a vote**: a locked choice stays. The seat's other choice is lowered, and the new person can raise their hand if the pointer has not passed.
- **A disconnected player during a vote**: the pointer treats them like everyone else, and their last confirmed choice counts.
- **A hand raised just as the pointer leaves**: the server's order decides, and the player sees what counted.
- **Seats cleared or removed**: their players become spectators.
- **A storyteller is removed, blocked or deletes their account**: the other storytellers carry on. If none is left, see FR-039.
- **The last storyteller leaves while others remain**: the others stay and see how long is left. If a storyteller returns within 15 minutes, the game carries on. Otherwise the session is deleted, and the others are taken out and told that the game ended because no storyteller came back.
- **Someone reconnects after the session was deleted**: their open page says that the game no longer exists.
- **Everyone leaves**: the same 15 minutes apply.
- **The script or rules pack changes**: the game is cleared, as on the board, and people keep their places.
- **A player's connection is slow**: they may see the pointer late, but never receive anything that others may not.

## Requirements *(mandatory)*

### Functional Requirements

**Getting in**

- **FR-001**: Each session MUST be reached by its code, from feature 002. Prefilled codes are random and impractical to guess. Attempts to enter MUST be limited, and a storyteller who chooses a short or common code MUST be told that others could guess it. There MUST be no list or search of other people's games.
- **FR-002**: Only people who are signed in and have chosen a display name MUST be able to enter. Anyone else MUST be taken through sign-in or sign-up and then to the game.
- **FR-003**: A person who opens the link MUST enter as a spectator, and MUST be able to sit in any empty seat without approval.
- **FR-004**: Storytellers MUST be able to change the session code, remove a person, and let them back in.
- **FR-005**: A wrong, replaced or deleted code MUST give the same answer. A removal MUST be explained without giving anything else away.
- **FR-006**: The system MUST limit how many games one account can have open to others, and how many people one game can hold.
- **FR-041**: Sessions are temporary. The system MUST delete a session, with its game, notes, chat and link, once no storyteller has been connected for 15 minutes, whether or not others are still there. Leaving, closing the page and losing the connection count the same. A server restart MUST NOT reset a countdown that is already running. If a storyteller was connected until the restart, the countdown starts then. Either way, storytellers MUST get at least one minute after the restart to return. Everyone still connected MUST see how long is left, once storytellers have been gone for 30 seconds.
- **FR-069**: A session's page MUST carry a link preview for chat apps, which read it signed out when its link is posted: the script's name, the site's name, the phase with its number, how many are alive once the game is under way, and how many seats are free. It MUST hold nothing that isn't public by FR-008, and no names at all. Only pages drawn for someone signed out carry it. Since a preview tells that a code opens a session, an exception to FR-005, previews MUST be limited per place a request comes from, and past the limit the page MUST look as it does for a wrong code. A preview shows the game as it stood when the app read the link, and doesn't change after.
- **FR-042**: When a session is deleted, everyone still in it MUST be taken out to a page that says why in plain words: the storyteller did not come back, or the storyteller closed the session. Someone removed from a session MUST be told that instead. The page MUST offer a way back to the front page.

**Who sees what**

- **FR-007**: Each person MUST receive only what their part in the game allows, as listed in "Who can do what". Hiding something on the screen after sending it does not count.
- **FR-008**: The script, mutators, circle, names, phase, timer, announced deaths, spent final votes, nominations, votes and who is disconnected MUST be public.
- **FR-009**: Assigning characters MUST send every seated player their own at once. Someone who sits down later gets no character until characters are assigned again. Nothing else may show a character to a player, except the final reveal. Assigning again after anyone was sent theirs MUST be confirmed. Later features may add other ways.
- **FR-010**: A change to hidden information MUST NOT reach other people in any form, including an empty update, a delay, or a difference in size or error.
- **FR-011**: A traveller's character MUST be public. Their alignment MUST be visible only to storytellers until the final reveal.
- **FR-012**: Showing a character's picture MUST NOT let anyone else, including the site that hosts the picture, learn which character a person has.
- **FR-047**: Everyone in the session MUST have the list of characters on the script, and the phase, the players alive and the usual characters for this many players, as on the board in 002. The night orders MUST be shown only to storytellers and to spectators with access to the board.

**Voting and timer**

- **FR-013**: Storytellers MUST be able to start, pause, resume, reset and close a live vote. Reset clears the votes and starts again. Nothing closes by itself once everyone has been asked.
- **FR-014**: The pointer MUST move clockwise in steps from the player after the nominee and finish on the nominee.
- **FR-015**: Players MUST be able to raise or lower their hand from the nomination until the pointer leaves them, with one button for each or the Space key for both. After that the choice is locked, and trying to change it says nothing. Starting the pointer keeps the hands that are up, and a reset lowers them. Of the vote, a player's screen shows only the votes it takes and these buttons. Outside a vote, Space or a button in the bar raises or lowers a hand to ask to speak: everyone sees it by day, and only storytellers at night. There is no such button during the final reveal or after the game.
- **FR-016**: Everyone MUST see raised hands, locked choices and the running total as they change.
- **FR-017**: The speed and countdown MUST be personal settings with defaults. Those of the storyteller who starts the vote apply to everyone.
- **FR-018**: Storytellers MUST NOT record votes by hand. They can use or restore a dead player's final vote at any time.
- **FR-019**: The system MUST NOT suggest or do anything after a vote.
- **FR-020**: Only storytellers MUST be able to start a nomination, after someone makes it aloud.
- **FR-021**: Everyone MUST see the same countdown timer. Only storytellers can control it.

**Seats and connections**

- **FR-022**: A disconnected player's seat MUST be kept for 3 minutes. After that, any spectator can take it. Leaving, or being freed by a storyteller, empties a seat at once.
- **FR-023**: Someone who takes over a seat MUST start with a blank screen and MUST NOT be sent anything the seat's earlier player knew. Public facts stay with the seat.
- **FR-024**: A player who returns to a seat that nobody has used since MUST get their own screen back.
- **FR-025**: After reconnecting, a person MUST see the game as it is now, and nothing they did may take effect twice.
- **FR-026**: Changes to the circle MUST appear to everyone as they happen, and private notes MUST move with their seats.
- **FR-027**: A running vote MUST pause when no storyteller is connected.

**Players' own screens**

- **FR-028**: Players MUST be able to set the character and alignment on their own screen, and mark other seats with a suspected character, alignment and reminder tokens, with the same popover and reminder tokens as storytellers (002, FR-013), but without shrouds.
- **FR-029**: Nobody else, including storytellers, MUST receive a player's private notes. They MUST never change the board.
- **FR-030**: Private notes MUST be saved and follow the player between devices. They are cleared when a new game starts.
- **FR-048**: While the character on a player's own screen is of a character type that sees bluffs according to the rules pack, and the game size has bluffs, that player MUST have a list for bluffs beside the circle, like the storytellers' list in 002 (FR-067). It MUST start empty and MUST only be filled in by the player, from all characters on the script. It MUST NOT show which characters are in play, or that the storyteller has chosen or sent bluffs. It is a private note (FR-029, FR-030).

**Storytellers**

- **FR-031**: A storyteller MUST be able to invite anyone in the game to become a storyteller. It takes effect only when they accept.
- **FR-032**: All storytellers MUST see the same board and have the same powers, except that only the owner can delete the game.
- **FR-033**: A storyteller MUST be able to step down while another remains. A game MUST always have at least one.

**Reveal and next game**

- **FR-034**: Each step of the final reveal MUST appear to everyone as it happens. The winner and unrevealed characters MUST NOT be sent early. Tokens MUST look as they do on the board, in the same places. One that has not been revealed MUST be empty, but a storyteller MUST be able to look at it by pointing at it. Storytellers MUST be able to reveal everyone who is left, one after the other, and to pause that. Someone with a reminder token that says they really are another character (the script format's `replace-character`) MUST be shown as that one, and only as that one. Until then only storytellers can know. Once it is finished, everyone MUST return to the normal screen, with the true characters in place of what players guessed.
- **FR-035**: Storytellers MUST be able to start another game with the same people, places and link.

**Text**

- **FR-036**: Spectators MUST have a text chat. Players MUST NOT receive it or any sign of it. Messages are shown as plain text and limited in length and rate. Spectators MUST see only the last 5 minutes: older messages disappear, and are not sent to anyone who enters later.
- **FR-037**: Storytellers MUST be able to read and write in the spectator chat, and spectators MUST be told that storytellers can read it. Storytellers see the messages of the whole game.
- **FR-052**: Text MUST be in a tray on the left of the circle, like those of FR-067 and FR-068 in feature 002, which T also opens and closes. It has a tab for everyone, one for spectators (FR-036) for those who have it, and one with each person there are messages with or who was just chosen. Its edge and its tabs MUST show how many messages are new. A storyteller who is alone in the session doesn't have it.
- **FR-053**: Players and storytellers MUST be able to write to everyone. Spectators read it and MUST NOT be able to write there.
- **FR-054**: A player MUST be able to write to anyone else who plays, dead or alive, by day and by night. Feature 006 limits text to the players beside them. [Enter] MUST show a button for a text chat and one for a voice chat on the token of each person this one can write to, storytellers included, until [Enter] or [Escape] is pressed, or anything else on the screen. The one for voice does nothing until voice exists. Only the two and the storytellers MUST receive the message. Storytellers read it in a tab for those two, where they cannot write, and the players MUST be told that storytellers read it.
- **FR-055**: Everyone MUST see that a message passes between two players, from which seat to which, but not what it says. Longer messages look larger and stay visible for longer. This is a public signal of the game.
- **FR-056**: A player MUST be able to write to each storyteller, a storyteller to any player, and a storyteller to each other storyteller. Each such conversation is between those two alone: no other storyteller or player receives it or any sign of it. A storyteller is shown by name with a crown.
- **FR-057**: FR-036's limits apply to all text: 5 minutes for everyone but storytellers, plain text, and limits on length and rate. A new game removes all of it.
- **FR-058**: Below a name in the circle, everyone MUST see that person's pronouns if they gave any in their account, in smaller letters. A change of their name or pronouns in the account MUST show at once, unless a storyteller gave the seat another name. Below that, an empty seat MUST say "Empty", and the seat of a player who isn't connected "Disconnected". A storyteller who isn't connected MUST have the same below their name.

**Board access for spectators**

- **FR-043**: Spectators MUST NOT receive any player's character or side by default, apart from the public characters of travellers.
- **FR-044**: A spectator MUST be able to ask for access to the board, once at a time. Only storytellers MUST learn of the request, and any of them can agree, decline or later withdraw access.
- **FR-045**: A spectator with access MUST see what storytellers see on the board and MUST NOT be able to change anything or manage the session. Access ends with the game.
- **FR-046**: Having been given access MUST NOT stop someone from taking a seat later. Whether that is fair is for the people at the table. (Dropped in December 2026: the rule was easy to get round, by leaving a seat or by becoming a storyteller.)

**Permissions**

- **FR-038**: The system MUST check every action against the person's current part in the game. Losing a part, by leaving, removal, sign-out, blocking or account deletion, MUST take effect within five seconds on every open device.
- **FR-039**: If the owner deletes their account or is blocked, the game MUST pass to another storyteller. If there is none, deleting the account deletes the game, and blocking counts as the storyteller leaving (FR-041).
- **FR-040**: LOTS admins MUST NOT get any extra access. They can enter a game only by its link, like anyone else.

### Who can do what

| Action | Storyteller | Player | Spectator | Others |
|---|---|---|---|---|
| See public information and the script | Yes | Yes | Yes | No |
| See the board: true characters, alignments, storyteller reminder tokens, unannounced deaths | Yes | No | Only with access, read only | No |
| See one's own character once it is assigned | - | Yes | - | - |
| Change the board, phase, timer, circle, votes or reveal | Yes | No | No | No |
| Raise a hand in a vote | No | Yes | No | No |
| Keep private notes | No, the board is shared | Yes | No | No |
| Sit in an empty seat | After stepping down | After leaving their seat | Yes, unless given board access in this game | No |
| Read and write in the spectator chat | Yes | No | Yes | No |
| Write to everyone | Yes | Yes | No, only read | No |
| Write to one player | Any player | Any other player | No | No |
| Read what two players write to each other | Yes | Only their own | No | No |
| Write to the storyteller | - | Yes | In the spectator chat | No |
| Change the session code, remove people | Yes | No | No | No |
| Invite a storyteller, or let a spectator see the board | Yes | No | No | No |
| Delete the game | Owner only | No | No | No |

"Others" includes signed-out people, members who are not in the game, and LOTS admins.

### Key Entities

- **Session**: A temporary place for a group, with one link, its people and their parts. It holds one game at a time.
- **Part**: What a person is in a session: storyteller, player or spectator. A person has one at a time.
- **Owner**: The storyteller the session belongs to. At first this is whoever created it.
- **Occupant**: The person in a seat, whether they are connected, and since when they have been away.
- **Player's screen**: One person's private record of their own character and alignment and their notes on other seats.
- **Live vote**: A nomination in progress, with the pointer's position, speed, each choice and whether it is locked.
- **Message**: Text, its writer, whom it is for and when it was sent.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Someone with an account gets from opening a link to sitting down in under 30 seconds, and someone new in under 3 minutes.
- **SC-002**: In recordings of full rehearsals, players and spectators receive no hidden information, and nothing at all when only hidden information changes.
- **SC-003**: Public changes appear on every connected screen within half a second on a normal home connection.
- **SC-004**: In 100 test votes with delayed connections, every screen ends with the same choices and total.
- **SC-005**: A player who reloads is back in their seat with an up-to-date screen within 3 seconds.
- **SC-006**: A group of ten plays a complete game, using another app only for voice.
- **SC-007**: Tests cover every row of "Who can do what" for every part, and every refusal leaves the game unchanged.
- **SC-008**: Players can vote and read their character on a phone.

## Assumptions

- Night communication (004) and voice and video (005) are separate features. Until 005, groups talk in another app.
- Storytellers who are away keep their part, so they can return to the board while the session exists.
- Nobody can delete messages. Storytellers can remove a person from the session.
- The session keeps its code and people from one game to the next. The owner has not confirmed this.
- Players are sent what they were assigned. To show a player a different character from their true one, the storyteller assigns that character and corrects the board once the first night has begun.
- Seeing each other's raised hands is part of the game, so they are public. Secret votes come with traits (007).
- The total and the usual number of votes required are public, because players can count them. An unannounced death is not reflected in either.
- A traveller's character is public, so turning a player into a traveller, or back, is visible to everyone.
- Storytellers see spectators by name. Players see only how many there are.
- Removing someone lasts until a storyteller lets them back in. Otherwise the same link would let them return at once.
- One account can have 3 sessions at once, and a session holds up to 20 players and 50 spectators. The owner has not confirmed these numbers.
- The 5-minute limit does not apply to storytellers, because the owner asked for it for players.
- Players and spectators are sent only the newest vote of the day. All of it was public, but remembering it is part of the game. Those who see the board have the whole history.
- The owner has not yet confirmed five items marked *(assumed)* in the notes: exile votes look different to players, a returning player gets their screen back, a player whose seat is removed becomes a spectator, a game keeps at least one storyteller, and the call-back signal moves nobody. The last belongs to 005.
