# Remote play: behaviour notes

Described by the owner from first-hand play on 2026-12-16. These are input for the later
specs. They record what should happen; the look, sounds and wording will be our own.
Items marked *(assumed)* were not stated and need confirming.

## Joining a game (003)

- Anyone can have an account on the server, but an account alone shows no games.
- Creating a session takes one button. Its code is filled in at random, and can be changed first.
  The storyteller chooses the rules pack and script inside the session. They start as the ones from
  the last game that storyteller ran.
- The session's address contains the code. Anyone signed in who has the link can enter as
  a spectator and take an empty seat.
- There is no public list of games.
- Sessions are not permanent. The server deletes a session and its game once its storytellers have
  been gone for 15 minutes. Anyone still there is taken out and told why. Leaving, closing the page
  and losing the connection are the same.
- Storytellers can remove someone, and replace the link so the old one stops working.
- Limit how many games one account can have open, because sign-up is open to anyone.

## Voting (003)

- A countdown from 3 runs first. It is on by default and can be turned off.
- A pointer then moves clockwise from the nominee. The next player clockwise votes first,
  and the nominee votes last.
- The pointer moves in steps and rests briefly on each player.
- A player's choice locks when the pointer leaves them.
- Only storytellers start nominations, after someone makes one aloud.
- The speed is a personal setting. The default is 0.7 seconds per player. The storyteller running the
  vote has their setting used for everyone.
- A storyteller can pause, resume or restart a vote.

## Setup and phases (003 and 004)

- Players see no character until a storyteller assigns them. That sends everyone theirs at once.
- Nobody's character can be changed by hand until the first night. Travellers are chosen by hand at any time.
- Someone who sits down later gets their character when a storyteller sends it.
- Those are the only times the app shows a player their character by itself. Someone made into a
  traveller sees a neutral traveller token, with no alignment.
- Mutators in play are visible to everyone.
- The rules pack decides, by game size, how many bluffs are given out. Storytellers send
  them through night communication.
- The rules pack also says which character types see bluffs. A player with a character of such a character type has a
  list for them on their own screen. They fill it in themselves after they are told. The app never does.
- There is no general undo. Storytellers can cancel an unfinished vote or final reveal,
  and return to the previous phase shortly after changing it.

## The board and the player's own screen (003 and 004)

- The storytellers' board holds the true state. A player's screen holds what that player
  has been told or believes. The two can differ, and that is normal.
- When a storyteller changes a character or alignment, nothing is sent to the player, including
  any sign that something changed.
- Storytellers tell the player at night, by talking or through night communication.
  A message gives information only. It does not update the player's screen.
- Players can change the character and alignment on their own screen if they wish. Only they see
  this, and it never affects the board.
- Public facts, such as announced deaths and spent final votes, do update for everyone.
- A death marked at night reaches nobody until a storyteller announces it by day. A death
  marked by day shows at once.
- Players can also mark other seats on their own screen with a suspected character and
  reminders. Only they see these.
- Reminders work the same way for players and storytellers: pick one that belongs to a
  character on the script, or write a custom one with any text.
- Someone who takes over a seat starts with a blank screen: no character, notes or reminders from
  the previous player. A storyteller tells them what they need to know.
- The final reveal uses the storytellers' board.
- The `distribute-roles` feature is the exception: a storyteller can use it to send every
  player their current character.

## Travellers (003)

- Travellers can join and leave at any time.
- Everyone sees a traveller's character on a neutral token. The app never shows their
  alignment to anyone but the storytellers, who tell the traveller themselves.
- Exile votes look different from execution votes for players too *(assumed)*.

## Seats and storytellers (003)

- A disconnected player can reconnect to their seat.
- People can be in a session without a seat, as spectators. They see only public information.
- Leaving a seat makes a player a spectator, so they can no longer talk.
- Text messages are in one pane on the left, with a tab for everyone, one for spectators, and one
  with each person there are messages with.
- Spectators only read what players and storytellers write to everyone.
- Players can write to the storyteller, and storytellers to any player. All storytellers share it.
- Spectators have their own text chat, which players cannot see. They have no other way to
  communicate. Storytellers can read and write in it, but nobody can delete messages.
- Text chats show only the last 5 minutes to anyone who is not a storyteller. Older messages
  disappear.
- Spectators see nobody's character by default. They can ask to see the board and, if a storyteller
  agrees, see what the storyteller sees. They cannot take a seat for the rest of that game.
- When a player leaves, any spectator can sit in the empty seat. No approval is needed.
  Public facts stay with the seat, such as being dead or having spent the final vote. The
  board keeps the seat's true state, but none of it is sent to the new player.
- A disconnected player's seat is kept for about 3 minutes, unless they leave or a
  storyteller frees it. After that, any spectator can take it.
- If they return later and the seat is still free, they can sit down again and get their own
  screen back *(assumed)*.
- Storytellers have a switch for editing the circle: add or remove seats, clear all seats,
  drag seats to move or swap them, and shuffle everyone into a random order.
- Everyone sees these changes as they happen. Tokens and reminders follow the seat, both on
  the board and in each player's private notes.
- A player whose seat is removed becomes a spectator *(assumed)*.
- A game can have several storytellers. They share the same view and data.
- A storyteller can invite someone to become one, and can step down afterwards.
- A game always keeps at least one storyteller *(assumed)*.

## Conversations (005)

- Players can join standing public locations, or invite someone to a private chat. The
  invited player is notified and can accept.
- Location names will be our own and editable by the storyteller.
- Everyone can see who is in a conversation, and can ask to join.
- Storytellers can enter any conversation. They join as visible participants, with camera
  and microphone, and never listen in unseen.

- Spectators can join any conversation to listen, without camera or microphone. Others see
  a single eye symbol, however many spectators are listening.
- Spectators and storytellers can follow a player: they go wherever that player goes. Going somewhere
  else themselves stops it. Others see them arrive as usual.
- Storytellers can sound a signal that calls everyone back to the main circle. It does not
  move anyone by itself. Starting a nomination does: it brings everyone back.

## Final reveal (003)

- A storyteller starts it with a button, and first picks which side won.
- They then click players to reveal their characters, and press a button to reveal the winner.
  Everyone sees each reveal as it happens.
- They can cancel at any time before it finishes. Characters already shown cannot be unseen.
- Once it is finished, everyone is back at the circle, with the true characters on the tokens.
- The button name and presentation will be our own.

## Night (004 and 005)

- When night begins, everyone returns to the main circle. Players cannot chat privately with each other
  until morning.
- Nobody, storytellers included, sees the cameras in the main circle at night.
- Everyone can still talk and hear each other in the main circle at night.
- Storytellers use night communication to give information or ask for a choice. It replaces
  the hand signals used at a physical table.
- A storyteller can ask to chat with a player, and a player can ask to chat with a
  storyteller.

## Night communication (004)

- A message is a row of building blocks in any order: preset phrases, good or evil, yes or
  no, an acknowledgement, numbers, players, characters and custom text.
- Preset phrases cover needs such as asking for a choice, naming the evil character type, listing
  characters not in play, and telling a player what they or someone else now is. They come from
  the rules pack, so each game can have its own. Characters on the script can add more. A pack without
  any gets general ones.
- Choosing a preset fills in the likely blocks. The storyteller can change, add or remove
  any of them before sending.
- A message can go to several players. They are not told who else received it, and each
  replies separately.
- The message opens by itself on the player's screen. They can answer any message with any reply: an acknowledgement, yes,
  no, players, characters or custom text. The app does not check that a reply fits the question.
- Storytellers see whether a message was opened. Players can reopen one and send more replies.
- Players can reopen the night's messages from a button until the night ends. Storytellers
  can look back at all messages and replies from the whole game.
- Other players see no sign that someone was sent a message or replied.
- Storytellers wake a player from their token, in a window about that player. Marks on the tokens show
  who was sent something, who understood, and whose answer is still to be read.
- Only characters that may see the board can be sent a copy of it, which the storyteller can change first.
- Messages can only be sent at night. Players cannot start one, only ask for a chat.
- The night order is a guide for the storyteller. It does not open or fill in messages.
- To show a player the board, the storyteller edits a copy first and then sends it. The
  copy does not update afterwards.

## Neighbour text (003, limited to neighbours in 006)

- Players can text only the seats directly beside them. Dead players are not skipped.
- It works by day and by night.
- Messages disappear after 5 minutes.
- Everyone sees an animation of a message passing between the two seats, but not its
  content. Longer messages look larger and stay visible for longer.
- Storytellers can read these messages, and players are told so.
- This is a deliberate public signal, not a leak under Principle II.

## Traits (007)

- A trait is a reusable special feature that a character can have, such as a secret vote.
- Characters get traits from data in the script, never from their name or ability text.
- Adding a trait should not require changes to unrelated parts of the game.
- Peeking at night is postponed, but the trait system should leave room for it.
