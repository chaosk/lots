# LOTS roadmap

The goal is an app where new game rules are easy to add. Remote play comes first. Each row becomes its own Spec Kit feature.

| # | Feature | Delivers | Depends on |
|---|---|---|---|
| 001 | Accounts | Discord and email-link sign-in, open sign-up, profiles, blocking | - |
| 002 | Storyteller board | Rules pack and script import, seats, character assignment, reminder tokens, night order, deaths, vote records, final reveal | 001 |
| 003 | Remote sessions | Joining by link, player screens they can edit, live votes, timers, reconnects, seat takeover, several storytellers, spectator chat, final reveal | 002 |
| 004 | Night communication | Building-block messages, replies, message history, sending a board copy | 003 |
| 005 | Voice and video | Main circle, public locations, private chats, spectator listening, following a player, call-back signal, night audio | 003 |
| 006 | Neighbour text | Private text between adjacent seats, with a public animation. Built with 003 | 003 |
| 007 | Traits | Reusable special features that rules packs and scripts can switch on | 004, 005, 006 |

A group can play a full remote game after 005. Until then they need another app for voice.

Behaviour for 003-007 is in [remote-play-notes.md](remote-play-notes.md).

## First traits (007)

- Secret votes, vote multipliers, and returning spent final votes
- Group votes that point at a player
- Replacing a player's character at the final reveal
- Public reminder tokens. The storyteller board already handles duplicate characters and characters kept out of the draw
- Extra preset phrases for storytellers, and preset player replies
- Sending all players their current characters (`distribute-roles`). The storyteller board already uses
  this feature to allow chosen assignments

## Decided

- Everyone needs an account for remote play. Guest seats may come later.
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
| Rules pack | Imported JSON describing a game: teams, setup numbers, game sizes and character library |
| Script | Imported JSON listing the characters available in one game |
| Game size | A named range of player counts with its own setup rules |
| Trait | A special feature that a character or mutator can have |
| Traveller | A player who can join or leave at any time and have either alignment |
| Exile | The vote to remove a traveller. It is separate from execution |
| Mutator | A public entry in a script or rules pack that changes the rules and belongs to no player |
| Bluffs | Good characters not in play, shown to an evil player. The rules pack sets how many |
| Reminder token | `Marker` in the code. A reminder on a seat, tied to a script character or written freely. Storytellers and players each have their own |
| Night communication | Private messages between storytellers and players at night, made of building blocks |
| Final vote | The single vote a player keeps after dying |
| Night order | The ordered steps for the current night |
