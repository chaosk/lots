# Research: Night Communication

Decisions from features 001 to 003 still apply.

## Delivering messages

- **Decision**: The current night's messages are part of the views. A player's view holds the messages
  sent to them and their replies. The board holds all of them.
- **Rationale**: Feature 003 already sends views only when they change, pads them and tests them for
  leaks. Messages gain all of that, and vanish from players' screens by themselves when the night ends.
- **Alternatives considered**: A separate stream of messages (its own rules for missed messages,
  reconnecting and expiry).

## Saving messages

- **Decision**: All messages of the game are saved in the session's state. The board shows only the newest
  night that has any, and storytellers request the others when they want to look back.
- **Rationale**: A long game has perhaps a hundred short messages, which is little next to the rest. Views
  stay small, and deleting a session, a game or an account needs nothing special.
- **Alternatives considered**: A history table (planned at first: more to keep in step, for nothing that
  anyone would notice); sending every night with each view (every vote would send them all again).

## Hiding other recipients

- **Decision**: Each recipient gets a delivery with its own random ID. Nothing in it names the message,
  the sender or a number of recipients.
- **Rationale**: Two players comparing what their browsers received could otherwise see that the IDs
  match.

## Presets

- **Decision**: An optional `messages` list in the rules pack, and on any character. Our core library fills
  one in, in the storyteller's browser, from the board it already shows. The server receives finished
  blocks only.
- **Rationale**: The storyteller always sees the final message, and the server has no second way to put
  hidden information into one.
- **Compatibility**: Format 1 already allows unknown fields, so older packs stay valid. How other apps
  treat the extra field on a character in a script is unknown, so the pack is the recommended place.

## Board copies

- **Decision**: A copy is its own small format, filled in field by field: seat names, characters, sides, life
  and reminder tokens. The browser builds it, and the server checks its shape and size.
- **Rationale**: Anything not chosen is never part of the copy. Deleting fields from the real board
  could miss one.

## Notifications

- **Decision**: Only inside the LOTS page, without sound. A message opens by itself. The page
  title does not change, and no system notifications are used.
- **Rationale**: Sound reaches the voice call, and titles and pop-ups show in shared screens and streams.
