# LOTS roadmap

The goal is an app where new game rules are easy to add. Remote play comes first. Each row becomes its own Spec Kit feature.

| # | Feature | Delivers | Depends on |
|---|---|---|---|
| 001 | Accounts | Discord and email-link sign-in, open sign-up, profiles, blocking | - |
| 002 | Storyteller board | Rules pack and script import, seats, character assignment, reminder tokens, night order, deaths, vote records, final reveal | 001 |
| 003 | Remote sessions | Joining by link, player screens they can edit, live votes, timers, reconnects, seat takeover, several storytellers, spectator chat, final reveal | 002 |
| 004 | Night communication | Building-block messages, replies, message history, sending a board copy | 003 |
| 005 | Voice and video | Main circle, public locations, private chats, spectator listening, following a player, call-back signal, night audio | 003 |
| 006 | Neighbour text | Private text only between adjacent seats, with a public animation. The text itself came with 003 | 003 |
| 007 | Traits | Reusable special features that rules packs and scripts can switch on: secret, weighted and dead-only votes, pointing votes, public tokens, chosen assignments sent out separately, characters kept from players | 004, 005, 006 |

With 005, a group can play a full remote game without another app.

Behaviour for 003-007 is in [remote-play-notes.md](remote-play-notes.md).

## First traits (007)

Delivered. The entries are listed in [the 007 contract](../specs/007-traits/contracts/script.md), and the example
pack has a character for each.

- Secret votes, vote multipliers, extra hands for the dead, votes only the dead take part in, and returning spent
  final votes
- Group votes that point at a player, for everyone or for one character type
- Replacing a player's character at the final reveal
- Public reminder tokens, tokens that count a seat as another character type, and tokens that wake a character at another's step
- Chosen assignments that wait on the board until the storyteller sends them out (`distribute-roles`)
- A mutator that keeps players from their characters (`characters-unknown`, LOTS's own)

Extra preset phrases and player replies were dropped. Night peeking (`open-eyes`) stays postponed.

## Decided

- Everyone needs an account for remote play. A server can also allow guests, whose accounts last only
  as long as they keep visiting.
- The app counts votes and shows how many are needed. What follows is up to the storyteller.
- Content arrives as two JSON files: a rules pack for the game and a script for the characters.
  LOTS ships only a small original example of each.

## Postponed

- Features made only for in-person play, such as passing a device around to show characters
- Night peeking, and the extra private text that goes with it

## Before any public launch

- Trademark search on the name, legal review, moderation and takedown process

## Working vocabulary

| Term | Meaning |
|---|---|
| Storyteller | The person running the game. A game can have several |
| Board | The storytellers' shared private view of the whole game. It holds the true state |
| Player's screen | What one player has been told or believes. It can differ from the board |
| Rules pack | Imported JSON describing a game: character types, setup numbers, game sizes and character library |
| Script | Imported JSON listing the characters available in one game |
| Game size | A named range of player counts with its own setup rules |
| Trait | A special feature that a character or mutator can have |
| Traveller | A player who can join or leave at any time and have either alignment |
| Exile | The vote to remove a traveller. It is separate from execution |
| Mutator | A public entry in a script or rules pack that changes the rules and belongs to no player |
| Bluffs | Good characters not in play, shown to an evil player. The rules pack sets how many |
| Reminder token | `Reminder` in the code. A reminder on a seat, tied to a script character or written freely. Storytellers and players each have their own |
| Night communication | Private messages between storytellers and players at night, made of building blocks |
| Final vote | The single vote a player keeps after dying |
| Night order | The ordered steps for the current night |
