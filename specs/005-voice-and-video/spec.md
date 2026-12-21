# Feature Specification: Voice and Video

**Feature Branch**: `005-voice-and-video`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Built-in voice and video: the main circle, public locations, private chats, spectators listening, following a player, a call-back signal, and talking at night."

The behaviour comes from the owner's description in [remote-play-notes.md](../../docs/remote-play-notes.md). With this feature, a group plays a whole game without another app.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Talk and see each other in the main circle (Priority: P1)

Everyone in the session meets in the main circle. Players and storytellers talk, with or without cameras.

**Why this priority**: The game is a conversation. Everything else here builds on it.

**Independent Test**: Put ten players, a storyteller and a spectator in a session and hold a conversation.

**Acceptance Scenarios**:

1. **Given** someone enters a session, **When** it opens, **Then** they hear the main circle. Their microphone and camera stay off until they turn them on.
2. **Given** a player or storyteller, **When** they first turn on a microphone or camera, **Then** they can choose the device and check it before others hear or see them.
3. **Given** someone speaks, **When** others look at the circle, **Then** they see who is speaking, and cameras appear at their owners' seats.
4. **Given** someone has no microphone or refuses access to it, **When** they play, **Then** they can still listen and use the rest of the app.
5. **Given** a person is too loud or quiet, **When** someone changes that person's volume, **Then** it changes only for them.
6. **Given** voice fails for someone, **When** they keep playing, **Then** votes, characters and the board still work, and voice returns by itself when it can.

---

### User Story 2 - Split off to talk by day (Priority: P1)

Players go to public locations or invite each other to private chats.

**Why this priority**: Small conversations are half of the game.

**Independent Test**: Hold a private chat and a conversation in a public location at once, and check who can hear what.

**Acceptance Scenarios**:

1. **Given** it is day, **When** a player chooses a public location, **Then** they move there at once, without asking.
2. **Given** it is day, **When** a player invites someone to a private chat, **Then** that person is notified and can accept or decline. If they accept, both move to the chat.
3. **Given** a conversation away from the main circle, **When** people outside it speak or listen, **Then** neither group hears or sees the other.
4. **Given** any conversation by day, **When** anyone in the session looks, **Then** they see who is in it.
5. **Given** a private chat, **When** another player asks to join, **Then** anyone in it can let them in.
6. **Given** someone is in a conversation, **When** they go to another place, **Then** they leave the first. A person is in one conversation at a time.
7. **Given** everyone has left a private chat, **When** the last person goes, **Then** it no longer exists.

---

### User Story 3 - Talk at night (Priority: P1)

At night everyone stays in the main circle without cameras. A storyteller and a player can talk privately without anyone noticing.

**Why this priority**: A visible night conversation tells everyone who was woken.

**Independent Test**: Record everything two other players receive while a storyteller and a player talk at night.

**Acceptance Scenarios**:

1. **Given** night begins, **When** people are in other conversations, **Then** those end and everyone is back in the main circle.
2. **Given** it is night, **When** anyone looks at the main circle, **Then** no camera is shown to anyone, storytellers included, and everyone can still talk and listen.
3. **Given** it is night, **When** a storyteller asks a player to chat, or a player asks for a storyteller, **Then** nobody else receives any sign of it, except the other storytellers.
4. **Given** a night chat is under way, **When** others look at or listen to the main circle, **Then** both people still appear there as before, and nothing shows that they are talking elsewhere.
5. **Given** a night chat, **When** both want to see each other, **Then** they can use their cameras in it.
6. **Given** a night chat is under way, **When** the storyteller is about to end the night, **Then** the app points it out. Ending the night ends the chat before anything public changes.
7. **Given** day begins, **When** people look at the circle, **Then** the cameras that were on before the night return.

---

### User Story 4 - Look after the conversations (Priority: P2)

Storytellers visit conversations, call everyone back and set up the locations.

**Why this priority**: It keeps a large group together, but players can manage without it.

**Independent Test**: Visit a private chat as the storyteller, call everyone back, and rename a location.

**Acceptance Scenarios**:

1. **Given** any conversation, **When** a storyteller enters it, **Then** they need no permission, and everyone in it sees that they are there. There is no way for them to listen unseen.
2. **Given** people are in several conversations, **When** a storyteller calls everyone back, **Then** everyone sees and hears a signal, and nobody is moved by it.
3. **Given** people are in several conversations, **When** a storyteller starts a nomination, for an execution or an exile, **Then** all other conversations end and everyone is moved to the main circle.
4. **Given** a nomination is open, **When** someone tries to go elsewhere, **Then** they are told to wait until it is finished or cancelled.
5. **Given** a rules pack that lists locations, **When** a session uses it, **Then** everyone sees those locations. People in a location the new pack lacks return to the main circle.

---

### User Story 5 - Listen as a spectator (Priority: P2)

Spectators listen to any conversation by day, without a microphone or camera.

**Why this priority**: It is the main pleasure of watching, but no game depends on it.

**Independent Test**: Put three spectators in one private chat and check what its members see.

**Acceptance Scenarios**:

1. **Given** a spectator, **When** they choose any conversation by day, **Then** they hear and see it without asking, and cannot speak or be seen.
2. **Given** one or more spectators are listening, **When** the people in the conversation look at it, **Then** they see a single eye symbol, whatever the number.
3. **Given** a player leaves or loses their seat, **When** they become a spectator, **Then** their microphone and camera stop at once.
4. **Given** it is night, **When** a storyteller and a player talk privately, **Then** spectators cannot listen and see no sign of it.

---

### User Story 6 - Follow a player (Priority: P3)

Spectators and storytellers follow a player from conversation to conversation.

**Why this priority**: It saves clicks for people who watch one player, who can otherwise move by hand.

**Independent Test**: Follow a player through a location and a private chat, then go somewhere else.

**Acceptance Scenarios**:

1. **Given** a spectator or storyteller, **When** they follow a player, **Then** they go to where that player is, and go along whenever the player moves.
2. **Given** someone is following, **When** they go somewhere else themselves, **Then** the following stops and they stay where they chose to go.
3. **Given** a storyteller follows a player into a chat, **When** they arrive, **Then** everyone there sees them, as on any visit. A spectator shows only as the eye.
4. **Given** it is night, **When** the followed player talks privately with a storyteller, **Then** spectators following them are not taken along and see no sign of it, and their following continues by day. A storyteller following them goes along, and is seen there.
5. **Given** the followed player leaves their seat or the session, **When** that happens, **Then** the following stops and the follower is told.

### Edge Cases

- **A request gets no answer**: it disappears after 30 seconds, and the person who asked is told that there was no answer.
- **Two people invite each other at once**: they end up in one chat.
- **Someone accepts after the chat has ended**: they stay where they are and are told.
- **Someone loses the connection in a chat**: the others see them in the main circle at once. Back within 10 seconds, they return to the chat if it still exists. Otherwise they go back to the main circle, and a night chat they were the player of ends.
- **Someone has the session open on two devices**: they hear and speak on the one they used last, so that there is no echo.
- **A nomination starts while someone is being invited or asking to join**: the request ends without an answer.
- **A nomination is finished or cancelled**: people stay in the main circle and can leave it again. Nobody is sent back to where they were.
- **A dead player**: they can talk and move like anyone else.
- **A player's microphone was on when a night chat began**: the main circle hears them fall silent, as it would for anyone who stops talking, and the app shows no other sign.
- **A storyteller takes a player's request while already in a chat**: they leave that chat first.
- **Several players ask for a storyteller at night**: storytellers see a list. Each player sees only their own request, and not how many others there are.
- **The voice server is down**: the session says so, and everything else works.

## Requirements *(mandatory)*

### Functional Requirements

**Talking**

- **FR-001**: Everyone in a session MUST be in exactly one conversation: the main circle, a public location or a private chat.
- **FR-002**: Players and storytellers MUST be able to use a microphone and camera. Both MUST be off on entering and turned on only by their owner.
- **FR-003**: People MUST be able to choose and test their devices, and set each other person's volume for themselves.
- **FR-004**: Sound and pictures MUST be sent only to people in the same conversation. Hiding them after sending does not count.
- **FR-005**: The app MUST show who is speaking in one's own conversation, and how loud they are.
- **FR-006**: The rest of the game MUST keep working when voice does not.
- **FR-007**: LOTS MUST NOT record or store sound or pictures.
- **FR-008**: Talking MUST NOT reveal people's network addresses to each other.

**Moving by day**

- **FR-009**: Players MUST be able to enter public locations freely, invite others to a private chat, ask to join one and return to the main circle at any time.
- **FR-010**: Everyone MUST see who is in each conversation by day, except that spectators appear as a single eye symbol.
- **FR-011**: Nobody MUST be moved into a private chat without accepting.

**Night**

- **FR-012**: When night begins, all other conversations MUST end and everyone MUST be back in the main circle. Public locations and chats between players MUST be unavailable until day.
- **FR-013**: At night, no camera in the main circle MUST be sent to anyone.
- **FR-014**: A storyteller and a player MUST be able to ask each other for a private chat at night. Requests, answers, the chat itself and its end MUST NOT reach anyone but the people in it and the other storytellers, directly or through any change others could notice in the app.
- **FR-015**: A night chat MUST end before the day is announced.

**Storytellers**

- **FR-016**: Storytellers MUST be able to enter any conversation without asking, and MUST always be shown to the people in it.
- **FR-017**: Storytellers MUST be able to send a signal that calls everyone back. It MUST NOT move anyone. Starting a nomination MUST end all other conversations, move everyone to the main circle and keep them there until the nomination is finished or cancelled.
- **FR-018**: Public locations MUST come from the rules pack. LOTS supplies a few with plain, original names. Nobody changes them during a session.
- **FR-019**: Nobody MUST be able to turn another person's microphone or camera on or off.

**Spectators and following**

- **FR-020**: Spectators MUST be able to listen to and watch any conversation by day, and MUST NOT be able to send sound or pictures.
- **FR-021**: Anyone who stops being a player or storyteller MUST lose the ability to send at once, enforced by the server.
- **FR-022**: Spectators and storytellers, and nobody else, MUST be able to follow one player. Going somewhere else MUST stop it.
- **FR-023**: For spectators, following MUST pause at night, without any sign that the followed player is in a private chat.

**Permissions**

- **FR-024**: The server MUST decide who may enter each conversation and what they may send. Being removed, blocked or signed out MUST end a person's voice and video within five seconds.

**Layout**

- **FR-025**: With cameras, each seat of the circle MUST be a square picture, with its name plate on the outer edge ("Seat N" and "Click to claim" while empty). The seat's round character token sits beside it, towards the middle of the circle, so that tokens stay separate from pictures. The storyteller's picture is in the top left corner, with their name below it. The trays stay on the left edge, the character list and the night orders on the right, and how the game stands in the bottom right corner.
- **FR-026**: On a server with voice, the squares are there from the start, also while nobody's camera is on. Each person can switch them off for themselves, and a window too small for them does without. On a server without voice, the board stays as it is in 002 and 003. Using it for a game played in person is out of scope.

### Who can do what

| Action | Storyteller | Player | Spectator |
|---|---|---|---|
| Speak and show a camera | Yes | Yes | No |
| Enter a public location by day | Yes | Yes | Yes, to listen |
| Start a private chat by day | Yes | Yes | No |
| Enter a private chat by day | Freely, and seen | After an invitation or being let in | Freely, shown as the eye |
| Ask for a private chat at night | With a player | With a storyteller | No |
| Enter another's night chat | Yes, and seen | No | No |
| Call everyone back | Yes | No | No |
| Follow a player | Yes | No | Yes |

### Key Entities

- **Conversation**: The main circle, a public location or a private chat, and who is in it.
- **Location**: A named public place that exists throughout the game.
- **Request**: One person asking another to chat, or to be let into a chat, until it is answered or expires.
- **Following**: Which player a spectator or storyteller is going along with.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A group of ten plays a complete game, night and day, using no other app.
- **SC-002**: Voices arrive within 300 milliseconds between people in the same region, so that they can talk naturally.
- **SC-003**: Moving to another conversation takes under 2 seconds, until the new one is heard.
- **SC-004**: In recordings of everything other people's devices receive, a night chat cannot be told apart from a person sitting quietly in the main circle.
- **SC-005**: No one receives sound or pictures from a conversation they are not in, in tests covering every row of "Who can do what".
- **SC-006**: 20 players, 3 storytellers and 50 spectators can share the main circle, with at least 12 cameras on.
- **SC-007**: Someone new gets their microphone working in under a minute.
- **SC-008**: Voice works in current Chrome, Firefox and Safari, and on iPhone and Android phones while the page is open.

## Assumptions

- Remote sessions (003) come first. Night communication (004) is separate and can be used during a night chat.
- The owner confirmed on 2026-12-16 that everyone returns to the main circle when night begins, that players cannot chat privately with each other at night, that the call-back signal moves nobody, and that a nomination moves everyone back.
- People stay in the main circle until the nomination is finished or cancelled, as the owner confirmed.
- One person in a private chat is enough to let someone in.
- A followed player is not told who follows them. They see visitors as usual.
- Spectators with access to the board cannot listen to night chats either.
- Muting by a storyteller is meant for accidents and noise. For lasting trouble, they can remove the person.
- Voice goes through LiveKit, run beside LOTS, as the project principles say. A trial on 2026-12-16 showed that a
  night chat can leave no trace for others, that moving is fast enough, and that the app can drive it from Rust. See
  [research.md](./research.md).
- During a night chat, the two people do not hear the main circle, as the owner confirmed.
- After a night chat, a microphone in the main circle is on only if it was on both before the chat and at its end, as
  the owner decided on 2026-12-19. Unmuting in the chat doesn't unmute the circle, and muting there keeps it muted. It
  changes only once the chat is over for both the session and the voice server, and they are told which it is.
- "The device they used last" is the page that was opened last, or where they pressed "Use it here".
- With cameras, a vote's card is below the circle on a phone, where there is no space between the pictures.
- Neighbour text is feature 006. Screen sharing, recording and background effects are not planned.
