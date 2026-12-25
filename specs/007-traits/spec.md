# Feature Specification: Traits

**Feature Branch**: `007-traits`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Traits: reusable special features that scripts switch on, from row 007 of docs/roadmap.md and the special entries the owner's rules pack uses. Decided with the owner on 2026-12-19."

## Context

A trait is a reusable special feature that a character has because of data in the script, never because of its name or ability text (Principle III). Scripts already name features in a character's `special` list, and seven of them work today (002 contracts/script.md). This feature gives every trait the same shape and adds six new ones.

The owner decided on 2026-12-19:

- Traits come only from the script's `special` entries.
- What others learn of a trait is decided for each trait, and written here.
- An entry's `time` limits when its action is offered.
- Night peeking (`open-eyes`) stays postponed. Extra preset phrases and replies are dropped.
- Five more traits are LOTS's own entries, which the owner's private pack uses (User Stories 8 to 12). Their names here are ours; no other publisher's names or wording are in the repository.

Terms: a *mutator* is the pack's name for characters in play that nobody is dealt (002). A *final vote* is the one vote a dead player has left (003).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Run a secret vote (Priority: P1)

The script has a character with a secret vote. When a vote starts, the storyteller can make it secret. Players then don't see who raises a hand, or how many do. Only storytellers follow it.

**Why this priority**: Votes are at the centre of every day, and this trait changes what players may know, so it must be right first.

**Independent Test**: With the trait on the script, start a vote with "Secret vote" on. Check that players and spectators receive no hands and no count, that each voter sees only their own hand, and that storytellers see everything.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "vote", "name": "hidden" }` is on the script, **When** a storyteller is about to start a vote, **Then** they have a "Secret vote" switch. Without such a character there is none.
2. **Given** the switch is on, **When** the vote starts, **Then** every raised hand disappears for players and spectators at once, and the running count and vote sounds are only for storytellers. Storytellers see the hands in grey.
3. **Given** a secret vote, **When** a player raises or lowers their hand, **Then** they see their own hand in grey, and once they have voted their token shows "?" instead of the count.
4. **Given** a secret vote, **When** anyone looks at it, **Then** "Majority is X" is shown, whatever the number of votes.
5. **Given** a secret vote has ended, **When** a player or spectator looks at the vote history, then or at any later time, **Then** they see that it was secret, and neither the hands nor the total.

---

### User Story 2 - Votes that count more, or less (Priority: P1)

A character's reminder tokens change how much a seat's vote counts. The script gives the number, which can be negative.

**Why this priority**: It changes vote results, which the storyteller relies on to decide executions.

**Independent Test**: Put two ×2 tokens of the character on one seat and let that player vote after two others. Check that the count goes from 2 to 6, and that a turned token doesn't count.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "vote", "name": "multiplier", "value": 3 }`, **When** one of its reminder tokens lies face up on a seat and that player votes after two others, **Then** the running count goes from 2 to 5.
2. **Given** several of its tokens on one seat, **When** the player votes, **Then** their vote is multiplied by each of them: two ×2 tokens make ×4, and ×2 with ×−1 makes −2.
3. **Given** a token is upside down, **When** that player votes, **Then** it doesn't count.
4. **Given** a multiplied vote, **When** anyone who may see the count looks at it, **Then** they see the multiplied count, as with any other vote. The tokens themselves stay as secret as other reminder tokens, unless they are public (User Story 4).
5. **Given** a secret vote (User Story 1), **When** a multiplied player votes, **Then** only storytellers see the multiplied count.

---

### User Story 3 - Point at a player together (Priority: P2)

Players of one character type, or everyone, point at a player while they talk. Everyone taking part sees the arrows move. The storyteller freezes the result with a countdown.

**Why this priority**: It is a new kind of vote, used by fewer characters than ordinary votes.

**Independent Test**: With a pointing trait for one character type, start it from the character. Check that that character type's players see each other's arrows live, that nobody else receives anything, and that the countdown freezes the result.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "ability", "name": "pointing", "time": "night", "global": "<character type>" }` is in play, **When** it is night, **Then** the storyteller can start a pointing vote from that character. By day they can't.
2. **Given** a pointing vote has started, **When** a player of that character type looks at the circle, **Then** they see every taking part player's arrow, and in the middle the player with the most arrows, and how many.
3. **Given** a pointing vote, **When** a player points, **Then** they may point at anyone, themselves included, change their arrow as often as they like, or take it back. Dead players take part too, without spending a final vote.
4. **Given** a pointing vote for one character type, **When** anyone else looks, other players and spectators included, **Then** they receive nothing about it, not even that it happens.
5. **Given** an entry without `global`, **When** a pointing vote starts, **Then** every player points, and everyone sees it.
6. **Given** a pointing vote, **When** the storyteller presses the countdown, **Then** everyone taking part sees 3, 2, 1, and then the arrows are frozen. The storyteller sees the result and decides what follows.

---

### User Story 4 - Reminder tokens everyone sees (Priority: P2)

Some characters' reminder tokens are public: everyone sees them on the seats.

**Why this priority**: It saves the storyteller announcing what a token shows, but games work without it.

**Independent Test**: Add a token of a character with the trait and one of another character to a seat. Check that players and spectators receive only the first.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "reminder", "name": "public" }`, **When** a storyteller puts one of its reminder tokens on a seat, **Then** everyone sees it there, with its words and the character's picture.
2. **Given** a public token, **When** a storyteller turns, rewrites or removes it, **Then** everyone sees that at once. Only storytellers can do it.
3. **Given** a seat with public and other tokens, **When** a player or spectator looks at it, **Then** they see only the public ones, and nothing about how many others there are.

---

### User Story 5 - Give back the final votes (Priority: P3)

A mutator lets the storyteller give every dead player their final vote back.

**Why this priority**: Few characters do it, and storytellers can already restore one final vote at a time (003 FR-018).

**Independent Test**: With the mutator in play by day, press its button. Check that every dead player who had spent their final vote has it again.

**Acceptance Scenarios**:

1. **Given** a mutator with `{ "type": "ability", "name": "ghost-votes", "time": "day" }` is in play, **When** it is day, **Then** its popover has a button that gives every dead player their spent final vote back. At night it has none.
2. **Given** the button is pressed, **When** everyone looks at the circle, **Then** they see the final votes back, as with any change to final votes.

---

### User Story 6 - Show everyone their character again (Priority: P3)

A mutator lets the storyteller send every player their current character, for example after characters were changed.

**Why this priority**: It is a convenience. Storytellers can already send characters at the start.

**Independent Test**: Change a player's character, then press the mutator's button. Check that each player sees their current character, and nobody sees anyone else's.

**Acceptance Scenarios**:

1. **Given** a mutator with `{ "type": "ability", "name": "distribute-roles" }` is in play, **When** a storyteller opens its popover, **Then** it has "Send everyone their character", as well as allowing chosen assignments as today. The entry's `time` limits when the button is offered.
2. **Given** the button is pressed, **When** each player looks at their screen, **Then** they see their current character, as when characters were first sent, even if it changed since.
3. **Given** characters were sent this way, **When** anyone else looks, **Then** they learn nothing about other players' characters, or about which of them changed.

---

### User Story 7 - Traits share one shape (Priority: P1)

Every trait, old and new, is defined the same way in the core. Adding one doesn't need changes in unrelated parts of the game.

**Why this priority**: The other stories build on it, and the rules pack format must not change under existing scripts.

**Independent Test**: Import the example script and the owner's script before and after. Every character keeps the same features, and only `open-eyes` is reported as not supported.

**Acceptance Scenarios**:

1. **Given** a script with the seven features that work today, **When** it is imported, **Then** they behave exactly as before.
2. **Given** a script with `{ "type": "player", "name": "open-eyes" }`, **When** it is imported, **Then** it is reported as not supported yet, as any other unknown entry is.
3. **Given** an entry with `time`, **When** its action would be offered outside that time, **Then** it isn't.

---

### User Story 8 - Counted as another character type (Priority: P2)

A player is dealt this character. On the board, the storyteller then gives their seat another character type's character, whose ability they use, and puts this character's token there. At the reveal, `replace-character` shows them as this character again. Until then, the app must count them in the automatic character type lists as the character type the entry names, because they aren't really on the board character's character type. This is a separate trait from `replace-character`, which is only about the reveal.

**Why this priority**: Without it, night messages and pointing votes include someone the storyteller has to take out by hand every time.

**Independent Test**: Deal a player this character, then give their seat a character of another character type on the board and add this character's token. Check that a message naming the board character's character type, and a pointing vote for that character type, both leave the seat out, that lists of the named character type include it, and that the player's own screen still shows what they were dealt.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "reminder", "name": "replace-type", "value": "<character type id>" }`, **When** one of its tokens lies face up on a seat, **Then** messages that fill in a character type's players, and pointing votes for a character type (User Story 3), count that seat as the character type in `value`, whatever character the board gives it.
2. **Given** such a seat, **When** a storyteller writes a message, **Then** they can still add or remove that player by hand.
3. **Given** the token is turned upside down or removed, **When** a list is filled in again, **Then** the seat is counted as before.

---

### User Story 9 - Extra hands for a dead player (Priority: P2)

A dead player whose seat has this character's token may raise one or two hands, without spending their final vote. Both the storyteller and the player must have put the token there, the player in their own notes, so that the player's screen never shows what the storyteller placed.

**Why this priority**: It changes vote counts, but for one character.

**Independent Test**: Try the four combinations of the storyteller's token and the player's own note on a dead player's seat, and check the count and final vote in each.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "vote", "name": "extra-hands", "value": 2 }`, **When** a dead player has put one of its tokens on their own seat in their notes, **Then** their vote lets them raise one hand or up to `value` hands.
2. **Given** the storyteller's token of that character also lies face up on that seat, **When** the player votes, **Then** each hand counts and no final vote is spent.
3. **Given** only the player's note is there, **When** they vote with any number of hands, **Then** it counts as one vote and spends their final vote.
4. **Given** only the storyteller's token is there, **When** the player votes, **Then** they vote as any dead player does: one hand, which spends their final vote.
5. **Given** either token is upside down, **When** the player votes, **Then** it counts as if that token weren't there.
6. **Given** any of these, **When** others look at the vote, **Then** they see the count as with any vote, and nothing about the tokens.

---

### User Story 10 - Waking at another's step (Priority: P2)

While this character's token lies on another player's seat, the character also shows in the night order at that player's character's step.

**Why this priority**: The storyteller would otherwise have to remember to wake the player at another time.

**Independent Test**: Put the token on a seat whose character has a night step. Check that the night order shows the token's character at that step too, and stops when the token is turned or removed.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "reminder", "name": "takes-turn", "value": "<token text>" }`, **When** its token with that text lies face up on a seat, **Then** the night order also shows this character, and who has it, at the step of that seat's character, on each night that step has.
2. **Given** the entry also has `"when": "<token text>"`, **When** no face-up token of the same character with that text lies on the seat of whoever has the character, **Then** it doesn't show at the other step.
3. **Given** the token is turned upside down or removed, **When** the night order is shown, **Then** the extra step is gone.
4. **Given** any of these, **When** a player or spectator without board access looks, **Then** they receive nothing of it, as with the rest of the night order.

---

### User Story 11 - Only the dead vote (Priority: P2)

While a character with this trait is in play and has its ability, only dead players and whoever has the character vote in executions. No final votes are spent, and no majority is needed.

**Why this priority**: It changes every execution vote while it lasts.

**Independent Test**: With the character dealt to a traveller, run an execution vote. Check who can vote, that no final vote is spent, and that it stops when a no-ability token is put on the seat or the traveller dies.

**Acceptance Scenarios**:

1. **Given** a character with `{ "type": "vote", "name": "dead-only" }` is dealt to a living player, **When** an execution vote runs, **Then** only dead players and that player can raise a hand.
2. **Given** such a vote, **When** a dead player votes, **Then** their final vote isn't spent.
3. **Given** such a vote, **When** anyone looks at it, **Then** it says no majority is needed, and the storyteller decides from the count (Principle III).
4. **Given** a reminder token whose text the rules pack lists in `noAbility` lies face up on that player's seat, or that player is dead, **When** a vote runs, **Then** it is an ordinary vote.
5. **Given** an exile vote, **When** it runs, **Then** it is unchanged: everyone can vote.

---

### User Story 12 - The pack names what takes an ability away (Priority: P3)

The rules pack lists the reminder token texts that mean a character has no ability for now, such as being poisoned. Traits that depend on having an ability use it.

**Why this priority**: Only User Story 11 needs it now.

**Independent Test**: Import a pack with `noAbility` and one without, and check User Story 11 in both.

**Acceptance Scenarios**:

1. **Given** a pack with `"noAbility": ["<token text>", …]`, **When** a token with one of those texts lies face up on a seat, whichever character it comes from, **Then** that seat's character has no ability for traits.
2. **Given** a pack without `noAbility`, **When** traits check for an ability, **Then** every character has one.

---

### Edge Cases

- **Secret vote switched during a vote**: it can't be. The switch is set before the vote starts.
- **A secret vote is restarted or cancelled**: it stays secret. Cancelling still uses no final votes.
- **A multiplier on a dead player's seat**: it multiplies their final vote like any other.
- **A multiplier of 0**: the vote counts nothing.
- **A multiplier on a traveller's vote**: it applies as on any seat.
- **A pointing vote while an ordinary vote runs**: it can't start until the vote ends, and the other way round.
- **A player leaves or is moved during a pointing vote**: their arrow goes, and arrows at their seat go too.
- **A disconnected player during a pointing vote**: their arrow stays as it was.
- **Two pointing traits in play**: each is started from its own character, one at a time.
- **A public token's character leaves play**: the token stays public, as tokens stay until removed (002).
- **`time` values**: the ones the format uses, such as `pregame`, `day` and `night`. An unknown value is reported, and the action is never offered.
- **`global` naming no character type of the pack**: reported on import, and the trait isn't offered.
- **`value` or `when` naming no token of the character**: reported on import, and the trait isn't offered.
- **`replace-type` naming no character type of the pack**: reported on import, and the trait isn't offered.
- **Two `replace-type` tokens on one seat that name different character types**: the one placed last counts.
- **Extra hands while the vote is secret**: the storyteller sees the hands counted as User Story 9 says. The player sees their own hands in grey.
- **Extra hands and a multiplier on one seat**: the hands are counted first, then multiplied.
- **A dead player with extra hands votes in an exile vote**: it is an ordinary vote, as dead players vote freely in exiles.
- **Two characters wake at the same step**: both show there, in the order of the script.

## Requirements *(mandatory)*

### Functional Requirements

**All traits**

- **FR-001**: Traits MUST come only from entries in a character's `special` list in the script. A trait MUST NOT depend on a character's name or ability text.
- **FR-002**: Each trait MUST be defined once in the core rules library, with its entry, its options, when it is offered, and what it changes. Adding a trait MUST NOT need changes to unrelated features.
- **FR-003**: The seven features that work today MUST keep working as specified in 002, 003 and 004.
- **FR-004**: An entry's `time` MUST limit when its action is offered. Unknown entries, `open-eyes` included, MUST be kept and reported as not supported yet.
- **FR-005**: For each trait, this spec states what each kind of viewer receives. The server MUST send nothing more, in any form, including the size or timing of updates (Principle II).

**Secret votes**

- **FR-010**: While a character with `vote` / `hidden` is on the script, storytellers MUST have a "Secret vote" switch for each vote, set before it starts.
- **FR-011**: In a secret vote, players and spectators without board access MUST NOT receive anyone else's hand, the running count, or the vote sounds. Each voter MUST receive their own hand, shown in grey, and "?" on their token once they have voted. Storytellers and spectators with board access see everything, with hands in grey.
- **FR-012**: "Majority is X" MUST be shown to everyone in every vote, secret or not.
- **FR-013**: No player or spectator without board access MUST ever receive the hands or the total of a secret vote, including in the vote history and at the final reveal. They see that it was secret. This narrows 003 FR-008 for these votes.

**Vote multipliers**

- **FR-020**: Each face-up reminder token of a character with `vote` / `multiplier` on a seat MUST multiply that seat's vote by its `value`, which may be negative or zero. Several tokens multiply together.
- **FR-021**: The running count MUST add the multiplied vote when that player votes. It is shown to whoever may see the count.

**Pointing votes**

- **FR-030**: While a character with `ability` / `pointing` is in play, a storyteller MUST be able to start a pointing vote from that character, at the times its `time` allows.
- **FR-031**: The players of the character type named by `global` MUST take part, dead or alive. Without `global`, every player takes part.
- **FR-032**: Taking part players MUST be able to point at any player, themselves included, change their arrow, or take it back, until the result is frozen.
- **FR-033**: Everyone taking part, and storytellers, MUST see every arrow as it changes, and in the middle the player with the most arrows and how many. There is no minimum.
- **FR-034**: Anyone not taking part MUST NOT receive anything about a pointing vote, not even that one is running. That those taking part see each other's arrows is a deliberate signal of this trait.
- **FR-035**: A storyteller MUST be able to start a 3-2-1 countdown, after which the arrows are frozen and the result kept. The app MUST NOT act on it (Principle III).

**Public reminder tokens**

- **FR-040**: Reminder tokens of a character with `reminder` / `public` MUST be shown to everyone, with their words and the character's picture, and changes to them at once.
- **FR-041**: Players and spectators MUST NOT receive any other reminder token, or how many there are.

**Final votes back**

- **FR-050**: While a mutator with `ability` / `ghost-votes` is in play, its popover MUST have a button that gives every dead player their spent final vote back, at the times its `time` allows.

**Characters again**

- **FR-060**: While a mutator with `ability` / `distribute-roles` is in play, its popover MUST have "Send everyone their character", at the times its `time` allows. It sends each player their current character, as at the start (003), and nothing about anyone else's.

**Counted as another character type**

- **FR-070**: While a face-up token of a character with `reminder` / `replace-type` lies on a seat, automatic lists of a character type's players, in messages and in pointing votes, MUST count that seat as the character type named in `value`. Storytellers can still change the list by hand. It changes nothing else, the reveal included.

**Extra hands**

- **FR-080**: A dead player who has put a token of a character with `vote` / `extra-hands` on their own seat in their notes MUST be able to raise from one to `value` hands.
- **FR-081**: If the storyteller's face-up token of that character is also on the seat, each hand MUST count and no final vote is spent. If only the player's note is there, the vote counts as one and spends the final vote. If only the storyteller's is there, the player votes as any dead player. An upside-down token counts as absent.
- **FR-082**: A player's screen MUST NOT depend on the storyteller's tokens.

**Another's step**

- **FR-090**: While a face-up token of a character with `reminder` / `takes-turn`, with the text in `value`, lies on a seat, the night order MUST also show that character at the step of the seat's character. With `when`, it MUST do so only while a face-up token of the same character with that text lies on the holder's seat.

**Only the dead vote**

- **FR-100**: While a character with `vote` / `dead-only` is dealt to a living player whose seat has no face-up `noAbility` token, execution votes MUST let only dead players and that player vote, MUST NOT spend final votes, and MUST say that no majority is needed. Exile votes are unchanged.

**Pack setting**

- **FR-110**: A rules pack MAY list `noAbility` reminder token texts. A face-up token with one of them on a seat means that seat's character has no ability for traits.

### Key Entities

- **Trait**: a feature named by a script entry, with its options (such as `value`, `time` and `global`), when it is offered and what it changes.
- **Secret vote**: a vote with the switch on. Its hands and total exist only for storytellers.
- **Pointing vote**: who takes part, each one's arrow, whether it is frozen, and the result.
- **No-ability texts**: in the rules pack, the reminder token texts that take an ability away.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every special entry in the owner's rules pack, the five of LOTS's own included, is either supported or reported as not supported, and only `open-eyes` is reported.
- **SC-002**: In tests for every kind of viewer, players and spectators without board access never receive a secret vote's hands or total, a pointing vote they don't take part in, or a non-public reminder token.
- **SC-003**: Vote counts with multipliers match a hand calculation in every tested case, including negative and combined values.
- **SC-004**: Arrows in a pointing vote appear for everyone taking part within one second of a change.
- **SC-005**: A storyteller can start a secret vote, a pointing vote or either mutator action in two presses or fewer.

## Assumptions

- The storyteller's button to start a pointing vote is in the popover of the character with the trait: the seat of whoever has it, or the mutator. Once it starts, everyone taking part points at the same time.
- Spectators with board access see what storytellers see, as in 003.
- A traveller's vote can be multiplied like any other.
- An exiled traveller is marked dead, so "dead" covers exiled for User Story 11.
- Players can already put a character's reminder tokens on seats in their notes (003), which User Story 9 relies on.
- Entry names are those of the publicly documented script format, which 002 already reads. Tests and examples use our own pack's character types and characters.
