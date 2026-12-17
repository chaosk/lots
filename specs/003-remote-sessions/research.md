# Research: Remote Sessions

Decisions from features 001 and 002 still apply: one server task owns each live game, each change is
saved before it is confirmed, and each person gets a whole view when theirs changes.

## Sessions and games

- **Decision**: A session is the saved game row from feature 002, plus a link, people and their
  parts. Its ID lasts. Starting another game replaces the game inside it.
- **Rationale**: The group keeps its link and places, and nothing has to be copied between rows.
- **Alternatives considered**: A new session per game (everyone must join again each time); separate
  session and game rows (two things to save together for no gain, since a session has one game).

## How long sessions last

- **Decision**: Delete a session 15 minutes after its last storyteller disconnects. The time is
  saved, so a countdown carries on through a server restart. A session whose storyteller was
  connected until the restart starts counting then. Nothing is deleted in the first minute after a
  start, so that a storyteller kept out by the restart can return.
- **Rationale**: The owner does not want permanent sessions. One rule covers leaving, closing the
  page and losing the connection, which the server cannot reliably tell apart. A game cannot go on
  without a storyteller.
- **Alternatives considered**: Deleting at once (a reload would end a game); separate rules for leaving
  and disconnecting (the same thing to the people involved).

## Keeping hidden information hidden

- **Decision**: Three separate view types: board, player and spectator. The player and spectator types
  have no fields for hidden information. A player's own character comes only from that player's screen
  record, never from the board.
- **Rationale**: Sending characters writes to each player's screen once. After that, no code path leads from
  a change on the board to the player, so a later change cannot leak by mistake.
- **Tests**: Generate pairs of random games that differ only in hidden state, and check that every
  other person's view is identical, byte for byte.
- **Side channels**:
  - Views are numbered per connection, not by the saved version.
  - Player and spectator messages are padded to a multiple of 256 bytes, so the length of a character's
    name does not show in network traffic.
  - Refusals to players never depend on hidden state.
- **Alternatives considered**: One view type with optional fields (a forgotten check leaks).

## Character pictures

- **Decision**: On entering a session, every browser loads the pictures of all characters on the
  script, in script order, and keeps them for as long as the page is open. Pictures come straight
  from their hosts, without a referrer.
- **Rationale**: The host sees the same requests from everyone. The HTML standard lets a page reuse a
  picture it has already loaded, whatever the host's caching rules say.
- **To prove**: A browser test with a picture host that forbids caching must count one request per
  picture, before and after characters are sent, in Chromium, Firefox and WebKit. Do this early.
- **Alternatives considered**: LOTS fetching and serving the pictures (it would host third-party
  content, and fetch addresses chosen by strangers).
- **Accepted**: A picture's host sees the network address of everyone who enters, as with pictures on
  any website.

## Live votes

- **Decision**: The server sends the vote's schedule: order of seats, start time, time per seat and any
  pause. Browsers draw the pointer themselves. The server locks each choice when its time is up,
  saves it, and sends the new view.
- **Rationale**: The pointer moves smoothly without a message per movement. Every lock is saved, so a
  restart continues from the last one.
- **Late choices**: The session checks the time before handling anything, so a choice that arrives
  after the lock is refused, even if it was waiting in line.
- **After a restart**: The vote comes back paused at the first unlocked seat.
- **Alternatives considered**: Sending each pointer step (jerky on slow connections); browsers deciding
  the lock (they disagree, and can be tampered with).

## Clocks

- **Decision**: Browsers estimate the difference from the server's clock by timing small messages on the
  live connection, and use the fastest of the last few.
- **Rationale**: Device clocks can be minutes out. The countdown, pointer and timer all need this.

## Slow connections

- **Decision**: Each connection holds only the newest view waiting to be sent. Chat messages wait in a
  short line, and a connection that falls too far behind is closed and reconnects.
- **Rationale**: One slow phone cannot delay the session or fill the server's memory, and skipping old
  views loses nothing because each is complete.

## Being connected

- **Decision**: Both sides check the connection every 10 seconds and give up after 20 without an answer.
  A person is connected while any of their devices is. This is kept in memory only. After a server
  restart, the 3 minutes start again for everyone.
- **Rationale**: A restart should not cost anyone their seat.

## Codes and links

- **Decision**: A session's address, `/sessions/{code}`, is also its link. The code comes from
  feature 002: prefilled with 8 random letters and digits, or chosen by the storyteller.
- **Rationale**: The owner wants a code that people can choose and say aloud. One address for everyone
  is simpler than a separate link for joining.
- **Guessing**: A random code has about 40 bits, and each account gets 30 attempts an hour, so finding
  one is impractical. A chosen code can be easy to guess. The app says so, and the storyteller can
  change it or remove someone. A code gives entry as a spectator only.
- **Previews**: Chat apps fetch links to preview them. The page looks the same for every code until
  someone signed in enters, so they learn nothing.
- **Alternatives considered**: A separate 128-bit link beside the code (safer with easy codes, but two
  ways in to explain).
- **After signing in**: Feature 001 must bring people back to the link. Discord sign-in already accepts
  a return path. Email sign-in needs one too, stored with the link it sends, so it works even when
  the email is opened on another device.

## Where parts and notes are saved

- **Decision**: People, parts and private screens are saved inside the session's state. A small
  table of session members, written in the same transaction, finds someone's sessions.
- **Rationale**: Permission checks and changes happen in one place, in order. Even with 20 players
  taking notes, the state stays small enough to replace on each change. Measure this during the
  rehearsal.
- **Alternatives considered**: A table for each (several things to keep in step with the live session).

## Text

- **Decision**: One table for every conversation, sent as separate messages. Spectators and players
  get the last 5 minutes, and storytellers the last 500 messages of the game. One function decides
  who sees a message, for new ones and for history.
- **Rationale**: Chat grows, and is not part of the game's state. One place to decide means that a
  private message can't reach someone through one way but not the other.

## Several servers

- **Decision**: Run one server for now. Session addresses contain the session's ID, so a load
  balancer can later send everyone in a session to the same server. If two servers ever hold one
  session, the saved version stops the second from writing. It then drops the session and its people
  reconnect.
- **Rationale**: Principle V asks for no redesign later, and Principle VII for nothing extra now.
