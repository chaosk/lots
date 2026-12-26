# Feature Specification: Storyteller Board

**Feature Branch**: `002-storyteller-board`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "A legally distinct, content-free tool for running hidden-character social deduction games. This first feature is the storyteller's private board, which remote play will build on. Content comes from two JSON files: a rules pack describing the game, and a script in the publicly documented format."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Import a rules pack and a script (Priority: P1)

Inside a session, the storyteller imports two files. The rules pack describes the game: its character types, setup numbers, game sizes and a library of characters. The script picks the characters for one game and can add its own.

**Why this priority**: LOTS has no game content built in, so nothing works without these.

**Independent Test**: Import an invented rules pack, then a script that mixes characters from the pack with one defined in the script, and check the resulting character list.

**Acceptance Scenarios**:

1. **Given** a valid rules pack, **When** the storyteller imports it, **Then** its character types, setup numbers, game sizes and characters are available to scripts.
2. **Given** a chosen rules pack, **When** the storyteller imports a script that lists characters by ID only, **Then** each character's details come from the pack.
3. **Given** a script that fully defines a character, **When** the storyteller imports it, **Then** that character is used without needing the pack, and replaces a pack character with the same ID for that script only.
4. **Given** a script with an ID that neither file defines, **When** the storyteller imports it, **Then** the import is refused and every unknown ID is listed.
5. **Given** either file has several errors, **When** the storyteller imports it, **Then** all errors are listed together, each naming the entry and field.
6. **Given** a file using features LOTS does not support yet, **When** the storyteller imports it, **Then** the import succeeds and the unsupported features are listed.
7. **Given** a game in progress, **When** the storyteller changes its rules pack or script, **Then** the app warns that this clears the game, and does so only if the storyteller confirms. The session and its code stay, and players keep their seats and names.
8. **Given** a file in the library, **When** the storyteller opens it, **Then** they see everything LOTS reads in it, and can download the original file.

---

### User Story 2 - Seat players and assign characters (Priority: P1)

The storyteller enters players in seating order, picks the characters in play and assigns them.

**Why this priority**: This is the minimum needed to start a game.

**Independent Test**: Set up a game for eight people and confirm every seat has one character from the chosen set.

**Acceptance Scenarios**:

1. **Given** the circle's controls are not open, **When** the storyteller drags or taps a seat, **Then** no seat is added, removed or moved.
2. **Given** the circle's controls are open, **When** the storyteller adds, removes or renames a seat, **Then** the circle updates and other seats keep their state.
3. **Given** the circle's controls are open, **When** the storyteller drops a seat on the bottom of another, on the top of another, or between two others, **Then** the two swap places, the seat moves to the place after the other, or it moves between them. While dragging, the board says which.
4. **Given** a seat with a character, reminder tokens and a final vote, **When** it is moved or swapped, **Then** everything attached to it moves with it.
5. **Given** the circle's controls are open, **When** the storyteller chooses to clear all seats and confirms, **Then** every seat and everything attached to it is removed, leaving an empty circle.
6. **Given** a player count, **When** the storyteller picks characters, **Then** the app hints at the number for each character type given in the rules pack, and allows any mix.
7. **Given** the number of chosen characters differs from the number of seats that need one, **When** the storyteller tries to assign them, **Then** the app explains the difference and assigns none.
8. **Given** the numbers match, **When** the storyteller assigns the characters, **Then** every seat receives one chosen character at random.
9. **Given** a mutator with the `distribute-roles` feature is in play, **When** the storyteller gives characters to some or all seats, **Then** those seats keep them and the rest are assigned at random.
10. **Given** no such mutator is in play, **When** the storyteller sets up the game, **Then** characters can only be assigned at random.
11. **Given** the rules pack sets a number of bluffs for this game size, **When** characters are assigned, **Then** a small tray opens on the left of the circle, with an empty place for each good character not in play that is still to be chosen.
12. **Given** the rules pack sets no bluffs for this game size, **When** characters are assigned, **Then** there is no sheet for bluffs.
13. **Given** the circle's controls are open, **When** the storyteller shuffles the seats, **Then** everyone lands in a random place, and everything attached to each seat moves with it. Seats that still have only a number stay where they are. After setup, the app asks for confirmation first.
14. **Given** the player count matches a named game size in the rules pack, **When** the storyteller sets up the game, **Then** the app shows the size's name.

---

### User Story 3 - Run the night (Priority: P1)

The storyteller follows the night order, marks deaths and places reminder tokens.

**Why this priority**: Tracking the night is the hardest part of running a game by hand.

**Independent Test**: Run a first night and a later night and compare the steps with the file's night order.

**Acceptance Scenarios**:

1. **Given** the first night begins, **When** the storyteller opens the night order, **Then** it shows the first-night steps in the file's order, with who has each character, and their reminder text when asked for.
2. **Given** a later night begins, **When** the storyteller opens the night order, **Then** it shows the later-night steps instead.
3. **Given** a character's player is dead, **When** the list is shown, **Then** the step stays visible and is clearly marked as belonging to a dead player.
4. **Given** a seat, **When** the storyteller adds a reminder token, **Then** they can pick one belonging to any character on the script, whether or not that character is in play, or write a custom one with any text.
5. **Given** a reminder token on a seat, **When** the phase changes or the character it came from leaves play, **Then** it stays until the storyteller removes it.

---

### User Story 4 - Mark and announce deaths (Priority: P1)

The storyteller marks deaths at night without players knowing, then shows them when the day begins.

**Why this priority**: Showing a death too early spoils the night. Forgetting one spoils the day.

**Independent Test**: Mark two deaths at night, remove one, start the day and announce the other.

**Acceptance Scenarios**:

1. **Given** it is night, **When** the storyteller marks a living player as dead, **Then** the board clearly shows an unannounced death, and the player still counts as living for everyone else.
2. **Given** a death was just marked at night, **When** the storyteller wants to record the cause, **Then** a shortcut offers the death reminders of characters on the script, and they can skip it.
3. **Given** an unannounced death, **When** the storyteller removes the mark, **Then** the player is living and nothing was ever shown.
4. **Given** the day begins with unannounced deaths, **When** the storyteller selects one again, **Then** that death is shown to everyone.
5. **Given** the day begins with unannounced deaths, **When** the storyteller does nothing, **Then** they stay marked on the board and are not announced automatically.
6. **Given** it is day, **When** the storyteller marks a living player as dead, **Then** it is shown to everyone straight away.

---

### User Story 5 - Run the day (Priority: P2)

The storyteller records nominations, votes and deaths. The app counts the votes, and the storyteller decides what follows.

**Why this priority**: Storytellers can count by hand, but mistakes here decide games.

**Independent Test**: Record a day with several nominations, and find each in the vote history with its voters, total and the number needed.

**Acceptance Scenarios**:

1. **Given** a nomination, **When** the storyteller records the nominator, nominee and voters, **Then** the app shows the total and the number required.
2. **Given** a vote, **When** it closes, **Then** nothing happens to the nominee, and the app suggests nothing.
3. **Given** any phase after setup, **When** the storyteller opens the vote history at the top of the screen, **Then** it lists every nomination of the game by day, and shows which had enough votes.
4. **Given** a dead player has used their final vote, **When** the storyteller records another vote for them, **Then** the app warns and lets the storyteller override.
5. **Given** a player has already nominated, or been nominated, that day, **When** it happens again, **Then** the app warns and lets the storyteller override.
6. **Given** a vote that ends in an execution, **When** the player dies, **Then** the storyteller marks them dead like anyone else.
7. **Given** a running countdown, **When** the storyteller pauses, extends or stops it, **Then** the remaining time changes to match, and reaching zero changes nothing else in the game.

---

### User Story 6 - Correct, resume and review (Priority: P2)

The storyteller can cancel certain actions, correct the board, resume after an interruption and review the game at the end. There is no general undo.

**Why this priority**: Losing a game two hours in is worse than not using the app.

**Independent Test**: Close the app mid-vote, reopen it and confirm that the game is unchanged.

**Acceptance Scenarios**:

1. **Given** a vote that has not finished, **When** the storyteller cancels it, **Then** it has no effect and no final votes are used.
2. **Given** a phase began within the return window and nothing has been recorded in it, **When** the storyteller presses the button that changes the phase, **Then** the previous phase resumes as they left it, including its votes. Changes made to players since are kept.
3. **Given** the return window has passed, or something was recorded in the new phase, **When** the storyteller presses the same button, **Then** the game goes on to the next phase.
4. **Given** the final reveal has started but not finished, **When** the storyteller cancels it at any point, **Then** the game continues as before.
5. **Given** a game in progress, **When** the app closes unexpectedly and reopens, **Then** the storyteller can resume with no confirmed change lost.
6. **Given** the storyteller starts the final reveal, **When** it opens, **Then** they first choose which side won, and that choice stays hidden until they reveal it.
7. **Given** the winning side is chosen, **When** the storyteller selects a seat, **Then** that seat's character is revealed, in any order the storyteller likes.
8. **Given** the reveal is open, **When** the storyteller reveals the winner, **Then** the winning side is shown, whether or not every character has been revealed.
9. **Given** the storyteller finishes the reveal, **When** the game ends, **Then** the circle is back as it was before the reveal, with every player's character, and which side won in the middle.

---

### User Story 7 - Travellers, mutators and other changes (Priority: P2)

Travellers come and go during a game. The storyteller can also add mutators, swap characters and change a player's alignment.

**Why this priority**: Travellers let people arrive late or leave early without spoiling the game.

**Independent Test**: Seat a traveller mid-game, exile another, remove one, and check the circle, the votes needed and the vote history each time.

**Acceptance Scenarios**:

1. **Given** a game that is being set up or is in progress, **When** the storyteller adds a seat and chooses a traveller character for it, **Then** it becomes a traveller's seat, and other seats keep their state.
2. **Given** a traveller, **When** the storyteller sets their alignment, **Then** they can be good or evil, whatever their character.
3. **Given** a traveller leaves at any point, **When** the storyteller removes them, **Then** the circle closes up, the votes needed follow the new player count, and the vote history still shows them.
4. **Given** a nomination, **When** the nominee is a traveller, **Then** it is recorded as an exile vote, not an execution vote.
5. **Given** an exile vote, **When** votes are counted, **Then** everyone in the circle may vote, living or dead, no final votes are used, and it needs at least half of everyone in the circle.
6. **Given** a day with both kinds of vote, **When** the storyteller opens the vote history, **Then** exile votes are clearly marked and show their own required number.
8. **Given** a script or rules pack with mutators of more than one type, **When** the storyteller adds them, **Then** they appear outside the circle, in order of type, and do not count as players.
9. **Given** a seat once the game has started, **When** the storyteller changes its character, **Then** it gets that character's usual alignment, unless the storyteller chose good or evil along with it. Alignment and living state can each be changed on their own, and the character first assigned to that seat stays on record.
10. **Given** an ordinary player, **When** the storyteller gives them a traveller character, **Then** they become a traveller and their alignment is cleared. An ordinary character, or none, makes them an ordinary player again.

---

### User Story 8 - Create a session (Priority: P1)

The storyteller presses one button to create a session, then chooses the rules pack and script inside it. The session has a code that people can read out, and that becomes its address.

**Why this priority**: Every game is played in a session. Choosing files first put a whole page between opening the app and starting.

**Independent Test**: Sign in with a new account, press "Create session" without touching anything, start with the example files and assign characters.

**Acceptance Scenarios**:

1. **Given** a signed-in member on the front page, **When** it opens, **Then** a session code is already filled in, and pressing "Create session" opens a session with that code.
2. **Given** the filled-in code, **When** the storyteller types their own instead, **Then** the session gets that code, with capitals and spaces tidied up.
3. **Given** a typed code that another session has, **When** the storyteller creates the session, **Then** the app says the code is taken and keeps what was typed.
4. **Given** an untouched code that another session has, **When** the storyteller creates the session, **Then** it opens with a different random code.
5. **Given** a member who has never run a game, **When** their new session opens, **Then** it has no files, and they can choose saved ones, import new ones or use the example files without leaving it.
6. **Given** a new session without files, **When** the storyteller adds players, **Then** they are seated, and keep their seats when files are chosen.
7. **Given** a member with sessions, **When** they open the front page, **Then** they can reopen or delete each one.
8. **Given** a code that no session has and one that belongs to someone else's session, **When** a member opens each address, **Then** both look the same.
9. **Given** a member who has chosen files in a session before, **When** they create another session, **Then** it starts with the files they chose last, says which they are and offers to change them. No seats, names or characters carry over.
10. **Given** either of those files is no longer in their library, **When** they create a session, **Then** it starts without files.
11. **Given** a session where nothing but seats has been set up, **When** the storyteller chooses other files, **Then** they change without a question.
12. **Given** a member with three sessions, **When** they create another, **Then** the app asks them to delete one first.

### Edge Cases

- **Duplicate character IDs in one file, or character types the rules pack does not define**: the file is refused and each problem is listed.
- **Overlapping game sizes, or character type numbers that do not add up to the player count**: the rules pack is refused and each problem is listed.
- **Missing night position**: the character has no night step. It can still act whenever the storyteller chooses.
- **Equal night positions**: steps follow their order in the file.
- **Missing or failed image**: a plain token shows the character's name and character type colour. The game never waits for an image.
- **Markup in imported text**: it appears as ordinary characters and is never run.
- **Two seats with the same character**: allowed when the storyteller changes a seat's character. Each seat has its own night step.
- **Circle editing during a vote**: it is unavailable until the vote finishes or is cancelled.
- **A player leaves during a vote**: the vote continues, and the storyteller can change or cancel it.
- **More players than the rules pack has numbers for**: no character type hint is shown. The app suggests making the extra players travellers.
- **The storyteller is signed out, blocked or deletes their account with a board open**: the board closes within five seconds and nothing more can be changed. After a sign-out or a block, the session is kept for the 15 minutes in FR-044.
- **Several sessions**: each is saved separately, and the storyteller chooses which to reopen.
- **Two people choose the same code at once**: one gets the session, and the other is told that the code is taken.
- **A code that is free again**: once a session is deleted, anyone can use its code.

## Requirements *(mandatory)*

### Functional Requirements

**Rules packs and scripts**

- **FR-001**: The storyteller MUST be able to import rules packs and scripts from the device or by pasting their text, and choose one of each for a session, without leaving the session.
- **FR-002**: The system MUST accept scripts in the publicly documented format, including file information, night order, characters listed by ID and full character definitions.
- **FR-003**: The system MUST look up each character in the script first, then in the rules pack. It MUST refuse scripts with characters found in neither, and MUST NOT supply missing content itself.
- **FR-004**: The system MUST report all import errors at once, naming the entry and field.
- **FR-005**: The system MUST display imported text as plain text.
- **FR-006**: The system MUST NOT include third-party content. It MUST include one small, original example rules pack and script, offer them in every session without files, and make clear that the storyteller is responsible for imported content.

**Setup**

- **FR-007**: The storyteller MUST be able to seat 5 to 20 players in an ordered circle. It MUST be drawn as a true circle, whatever the shape of the window.
- **FR-008**: The system MUST hint at the number of characters per character type given in the rules pack for the player count. The hint MUST NOT block any mix. If the pack has no numbers for that count, no hint is shown.
- **FR-009**: The storyteller MUST be able to assign the chosen characters at random. Choosing who gets which character beforehand MUST be possible only while a mutator that allows it is in play. From then until the first night, a player's character MUST NOT be possible to change, except by assigning all of them again or making the seat a traveller's.
- **FR-010**: The storyteller MUST be able to record as many bluffs as the rules pack sets for the game size. Bluffs are good characters that are not in play.

**Running the game**

- **FR-011**: The system MUST track the current phase and the day or night number.
- **FR-012**: The system MUST build the night order from the script, and show which of its characters are in play. It is a guide to read only: there is nothing to tick off. Each step has its character's picture, or else its first letter. The rules pack's own steps that begin and end a night have a moon and a sun.
- **FR-013**: The storyteller MUST be able to add, turn upside down, rewrite and remove reminder tokens. Reminder tokens are round, either tied to a character, with its picture and name, or custom text. They are added from a place beside a seat, towards the middle of the circle. Choosing one shows those of characters in play and those not in play apart, searches all of them, and offers custom text. A turned token is kept but doesn't count for now; only custom text can be rewritten. A seat's tokens stack towards the middle and spread out when pointed at, or on a phone when tapped. What can be done with a token shows on the token itself. Its words follow its lower edge below a picture, or stand in the middle without one, and it has no character type colour. Moving a token to another seat is done by removing it and adding it again.
- **FR-014**: The system MUST record nominations, voters, totals, deaths and returns to life. Voters are those whose hand was up when the pointer of [003](../003-remote-sessions/spec.md) passed them: nobody records them by hand. Every nomination of a traveller MUST be recorded as an exile vote and named as one in the vote history.
- **FR-015**: The system MUST show how many votes there are and how many it takes, never as "x out of y". Before a vote today has reached the majority it says "Majority is Y". After that, a later execution vote says "Y to tie, Z to execute", or only "Z to execute" if today's highest was already tied. Where the pack lets the first or the last of two equal votes decide (FR-082), it only ever says "Z to execute". The storyteller MUST be able to change that number for one vote. The app MUST NOT do anything after a vote by itself: once everyone has been asked, the vote stays until the storyteller closes it, or marks the nominee for execution. A mark is public, replaces an earlier one, can be removed, and kills nobody.
- **FR-016**: The system MUST track each dead player's final vote, use it when that player votes in an execution vote, and let the storyteller use or restore it with a small mark on the token. Where the pack says that the dead never vote for an execution, or always can (FR-082), there is no final vote and no mark.
- **FR-017**: The system MUST provide a countdown timer that the storyteller can start, pause and extend.
- **FR-018**: The storyteller MUST be able to ignore every hint and override every rule warning.

**Recovery**

- **FR-019**: The storyteller MUST be able to cancel an unfinished vote, cancel an unfinished final reveal, and return to the previous phase within a short window (FR-074). The system does not provide a general undo.
- **FR-020**: The system MUST save every confirmed change and offer to reopen sessions until they are removed under FR-044.
- **FR-021**: The storyteller MUST be able to delete sessions, rules packs and scripts.
- **FR-022**: The storyteller MUST be able to add and remove mutators defined in the script or rules pack. A mutator allows chosen assignments when its entry has the `distribute-roles` feature, whatever its name.
- **FR-023**: Changing the rules pack or script MUST clear the current game. If that loses anything but the circle of players, the storyteller MUST confirm it first. The session keeps its code, and its players keep their seats and names. Nothing else about them is kept.
- **FR-024**: The storyteller MUST be able to correct a seat's character, alignment, living state, final vote and reminder tokens directly at any time, except that a player's character is fixed until the first night (FR-009). A character is chosen from large round tokens in rows of at most seven around the middle, a character type at a time, each with a glow in its character type's colour, and an empty token at the end for none. It is chosen with its usual alignment, or as good or evil. The characters of the script and those in play are listed first, other travellers are listed apart, and a search finds every character. Living state changed at night follows FR-034.
- **FR-025**: A rules pack MUST be able to define:
  - its name, author and version
  - character types, each with an ID, display name, colour, kind (ordinary players, travellers or mutators), and side for ordinary character types. A pack can have several character types of one kind
  - the number of characters per character type for each player count
  - named game sizes, each with a range of player counts, and the number of bluffs
  - the share of votes needed for an execution and for an exile, and whether each counts living players or everyone
  - how often the dead vote, who a tie is for, how many nominations a player has in a day, and the names of the two sides (FR-082)
  - a library of characters, written the same way as characters in a script
- **FR-026**: Character type names, side names, setup numbers, game-size rules and rules for votes MUST come from the rules pack and MUST NOT be built into the system.
- **FR-027**: A game MUST keep using the exact rules pack and script it started with, even if the saved originals are edited or deleted.
- **FR-028**: The storyteller MUST be able to make any seat a traveller's by choosing a traveller character for it, at any time except during an open vote, and turn it back by choosing another character or none. Before the deal, only traveller characters can be chosen this way. A traveller's alignment MUST be set separately from their character. Travellers MUST be removable at any time.
- **FR-029**: Exile votes MUST NOT use final votes or count towards the daily nomination limits.
- **FR-030**: The system MUST keep the character each player was first assigned separate from their current character and alignment. Changing the current ones MUST NOT change that record.
- **FR-031**: The circle can be changed exactly while its part of the controls is open (FR-063), without a switch of its own. Then the storyteller can add, remove and rename seats, clear all seats, shuffle the named seats among their places, drag seats to move or swap them, and clear the board (FR-075). Only then does the middle of the circle show the number of players and the game size.
- **FR-032**: Everything attached to a seat MUST move with it, including its character, alignment, living state, final vote and reminder tokens.
- **FR-033**: The system MUST provide a final reveal in which the storyteller chooses the winning side, reveals characters one seat at a time, reveals the winner when they choose, and can cancel until it is finished. Finishing it MUST bring back the normal screen with the circle, tokens and reminder tokens as they were, and the winning side in the middle. The finished game can be looked at but not changed, so what would change it MUST NOT be offered, and starting another game takes its place. It MUST start from its own button, with a question of its own, and not from among the session's files.
- **FR-034**: A death marked at night MUST be visible only to storytellers until one of them announces it by day. A death marked by day MUST be shown to everyone at once.
- **FR-035**: The system MUST clearly show unannounced deaths on the board, and MUST NOT announce them by itself. The token of a seat with an unannounced death has a see-through shroud with an eye, which only storytellers see. By day, pressing it announces the death, and says so when pointed at.
- **FR-036**: After marking a death at night, the storyteller MUST be asked for its cause, with the reminder tokens that the rules pack counts as death reminders, or skip it. That reminder token goes by itself once the death is announced, or taken back.
- **FR-037**: The votes needed and the night order MUST treat a player with an unannounced death as living, and the night order MUST show the mark beside their step.

**Who can do what**

- **FR-038**: Only a signed-in member who has chosen a display name MUST be able to import files or create, open or change sessions.
- **FR-039**: The member who creates a session is its storyteller, and in this feature the only person with access to it. Rules packs, scripts and sessions MUST be listed, opened, changed and deleted only by the member they belong to.
- **FR-040**: Asking for someone else's session, rules pack or script MUST give the same answer as asking for one that does not exist. There is one deliberate exception: creating a session with a code that is in use says that it is taken. FR-048 limits how often someone can try.
- **FR-041**: LOTS admins MUST NOT get any extra access to other members' sessions, rules packs or scripts.
- **FR-042**: The system MUST check every command against the person's part in that session, not only when the board opens. Storyteller is the only part in this feature. Later features add others.
- **FR-043**: Signing out, being blocked or deleting the account MUST close that person's open boards within five seconds, and no later command from them may take effect.

**Keeping sessions**

- **FR-044**: Sessions are temporary. The system MUST delete a session and everything in it once its storyteller has been gone for 15 minutes, whether or not it has a game. Closing the page and losing the connection count the same. A server restart MUST NOT reset a countdown that is already running. If a storyteller was connected until the restart, the countdown starts then. Either way, storytellers MUST get at least one minute after the restart to return. Rules packs and scripts stay in the member's library.

**Sessions**

- **FR-045**: A member MUST be able to create a session with one button, without choosing anything first. The session code MUST already be filled in with 8 random lowercase letters and digits that are hard to confuse and spell no words, from a secure source, shown in two groups such as `k7mr-2xpd`. If that code is in use and the member has not changed it, the system MUST pick another.
- **FR-046**: A member MUST be able to type their own code: 4 to 40 letters a-z, digits and single hyphens. Capitals MUST count as small letters, and spaces MUST become hyphens. A code MUST be unique among the sessions that exist. When a typed code is in use, the system MUST say so and keep what was typed.
- **FR-047**: A new session MUST start with the rules pack and script that its creator last chose in any session, as long as both are still in their library. Otherwise it MUST start without files. Nothing else carries over. A session MUST show which files it uses and how to change them. Its storyteller MUST be able to seat players before choosing files, and everything that needs files MUST ask for them first.
- **FR-048**: A member MUST NOT have more than 3 sessions at once. The system MUST limit how many times an hour each member can try to create one.
- **FR-049**: A session's address MUST contain its code. It MUST look the same for a code that no session has and for someone else's session.

**Looking at files**

- **FR-050**: A member MUST be able to look at each of their rules packs and scripts in the library: character types, setup numbers, game sizes, vote requirements, characters with their abilities, reminder tokens and night instructions, the order of both nights, extra rules, and anything LOTS does not support.
- **FR-051**: A member MUST be able to download each of their files exactly as it was imported. A script whose rules pack is no longer in the library can still be downloaded.

**Keyboard and quicker setup**

- **FR-052**: The board MUST have single-key shortcuts: 1 for arranging the circle, 2 for the rules pack and script, 4 for mutators by type (each again to hide the controls), 5 for choosing characters (again to hide them; once the game is under way, the characters on the script), C for the characters on the script (again for their text, and again to close it), O for the order of tonight or the next night (the same way), G for ending the game once it is under way, T for text messages (again to hide them, see feature 003), V for voice (the same way), comma for the camera, full stop for the microphone and Backspace for going back to the circle from any chat (see feature 005), N for going to the night or the day, L for the session and leaving it, and / for the list. They MUST NOT act while someone types, while a question is open, or together with Ctrl, Alt or Command. L MUST NOT leave by itself: it opens the session, which has the button for that.
- **FR-053**: A member MUST be able to switch the shortcuts off for their browser. Everything a shortcut does MUST also be possible without it.
- **FR-054**: A script or rules pack MUST be accepted when it is pasted while the session's files are shown. A pasted script is played at once, unless that loses something, in which case FR-023 applies.
- **FR-055**: The storyteller MUST be able to choose characters from a view of every character that can be assigned, as round tokens with their name and picture but without their text, grouped by character type. A row has at most seven of them, and a character type's rows are about equally long. A button MUST put the characters of each character type in a random order, for that storyteller only and until the view closes. Choosing bluffs has no such button. It changes nothing about the game. It lies over the circle, which stays where it is with the storytellers, until the characters are assigned or the storyteller closes it. A cross, Escape or a press beside it closes it, but not a press on the controls, trays or sheets. A whole script of 25 characters MUST fit on a laptop's screen without scrolling. Pointing at a character shows its text. While choosing characters, the number chosen and usually needed for each character type MUST always be in view. Characters that change the setup MUST be marked, with a reminder to adjust the numbers once one is chosen. The system does not change the numbers itself.
- **FR-056**: A character that its file never lets be assigned MUST NOT be choosable, and MUST be possible to give to a player once characters have been assigned. A character can be chosen more than once only if its file lets several players have it, or if a chosen character or a mutator in play allows that for its side. Only then, and once it is chosen, MUST it show how many there are, with a way to add and take away one. If what allowed it goes, the chosen characters MUST stay, the board MUST point them out, and assigning them MUST be confirmed.
- **FR-057**: The storyteller MUST be able to add a seat with one button. It is called "Seat N" until it has a name. N is always its place in the circle: when seats are moved, swapped, added or removed, what is in them moves and the numbers stay.
- **FR-058**: The storyteller MUST be able to open a list of the characters on the script beside the circle, first only their names by character type, then also their abilities. It MUST show nothing about the current game, so that it can be shown to players.
- **FR-059**: The storyteller MUST be able to open the order of the first night and of the other nights at any time, as names or with the reminder text. Each lists every step of the script, shows which characters are in play and which player has each, and marks the others as not in play. It MUST NOT open or close by itself. If one is open when a night begins, it changes to the order for that night.
- **FR-060**: The names of the script and the rules pack, the phase and the number of players alive MUST always be in view, with the time a night or a day began, and a lost connection MUST be shown there. The number alive reads "X/Y alive", followed by "+Z travellers" while there are any, and has no underline.
- **FR-061**: The lists of FR-058 and FR-059 MUST need no heading or buttons of their own: pressing a list's tab, its key or the list itself opens it with names, then with text, then closes it.
- **FR-062**: Inside a session, the top of the screen MUST be only about the game. From the left it has the buttons for the controls, the phase, ending the game and, for those who see the board, the vote history. Then come the timer, a player's night messages, the session and the shortcuts. It MUST NOT repeat what FR-060 shows, or show the code. The session's button opens the code, a way to copy its full link, the people, and leaving. Only a storyteller is told what happens afterwards, when it would end the session. Even there the code MUST be covered until someone points at it, taps it or reaches it with the keyboard. The links to the library, the account, administration and signing out are on the other pages.
- **FR-063**: The controls MUST be on the left of the circle and the lists of FR-058 and FR-059 on its right. The trays of FR-067 and FR-068 are between the controls and the circle. The controls have four parts, in the order of their keys: the circle, the game's files, mutators, and characters, which are there only while setting up. On narrow screens the circle comes first, then the trays and lists, then the controls. When something beside the circle opens or closes, the circle MUST go straight from where it was to its new place, without a jump. If the controls, text (feature 003) and a list would leave too little for the circle, opening text MUST hide the controls, and opening one of the others MUST close the text.
- **FR-064**: A seat without a character MUST be shown as an empty token with the player's name.
- **FR-065**: Rules packs and scripts MUST be able to give a rule for two characters that are on the same script (a pair rule). A pair rule MUST be shown only if both characters are on the script. If the script and the pack both have a rule for the same two characters, the script's counts. The list of FR-058 MUST show the pair rules after the characters, first only the names of the two characters, then also the text.
- **FR-066**: Pair rules MUST be shown only in the list of FR-058, for every two characters on the script, whichever characters are chosen or in play. Setup, the game's details and players' details MUST NOT show them. Pair rules are only shown: the system changes nothing by itself.
- **FR-067**: While a game's size has bluffs and characters are assigned, a tray with the bluffs MUST be available on the left of the circle. It shows them as tokens, with an empty place for each that is missing, and MUST NOT be larger than that. It opens by itself when that begins, unless the storyteller has another list open and there is no space for both. Its name is on its edge, stays where it is, and only opens and closes it. Selecting a place in it opens a view titled "Select a bluff" in place of the circle, like the one of FR-055, in any phase. Choosing a character puts it in that place and closes the view; choosing the one already there empties the place. Characters in play, and those in another place, are marked there and MUST NOT be choosable. Choosing a character that isn't good MUST be confirmed.
- **FR-068**: While mutators are in play, a tray with them as tokens, in order of type, MUST be available below the one of FR-067. It looks and opens the same way, and each MUST open and close without closing the other. Selecting a mutator opens the part of the controls that changes mutators. For someone who can't change them, it shows what that mutator does in the tray instead.
- **FR-069**: A rules pack MUST be able to say which character types of players see bluffs. The library shows it. On this board it changes nothing. It decides which players get a place for bluffs on their own screens ([003](../003-remote-sessions/spec.md), FR-048).
- **FR-070**: The app MUST call the thing a player has a character everywhere, and never a role. Names that other formats fix, such as `distribute-roles` in a script, stay as they are.
- **FR-071**: From the first night on, for storytellers and spectators who see the board, a button at the top of the screen MUST open the vote history over the board: a table of every nomination of the game, the newest day first, with its time, nominator, nominee, type, votes, votes needed and voters. It MUST mark those with enough votes, and leave out cancelled ones.
- **FR-072**: The controls MUST be hidden once characters are assigned, once the game starts and whenever the phase changes after that, and come back if the storyteller returns to setting up. The storyteller MUST be able to hide and show them at any time, with the first button at the top of the screen, their keys, or by pressing the open part again. While they are hidden, the circle has their space. A selected seat's details open in a popover beside its token, on the side away from the middle, or at the bottom of the screen on a phone. Only while the circle is arranged do they open in the controls, with renaming, swapping and removing.
- **FR-073**: Nominating and voting MUST NOT need the controls. By day, a token that a storyteller selects makes that seat the nominator: a hand pointing outwards lies over every other token, and selecting one nominates that player. The seat's popover opens at the same time, with changing its character and side, and nominating themselves. It doesn't repeat the player's name or character, and is in front of the other tokens unless one is pointed at. A dead nominator needs no confirmation. The middle of the circle shows who nominated whom, the votes and what it takes, with Start, Pause or Resume, Reset, Mark, Remove mark and Close. Closing it before the pointer starts takes the nomination back; after that it counts as a vote.
- **FR-074**: One button MUST change the phase. It only says "Go to night" or "Go to day". Pressed within the return window of FR-019, it MUST go back to the phase before, as it was left, unless someone was nominated or a night message (feature 004) was sent since. Otherwise it goes on to the next phase. Before characters are assigned, it only switches between night and day, and nothing starts (FR-086). The time left for going back MUST NOT be shown. Within the window, the first night can also go back to setting up, from the circle's part of the controls.
- **FR-075**: The storyteller MUST be able to clear the board at any time. That goes back to before the game: characters, deaths, reminder tokens, bluffs and votes are gone, and everyone keeps their seat and name. If it loses anything, it MUST be confirmed.
- **FR-076**: The board MUST look slightly different at night: a blue tint, and a small moon beside the name of the phase. The day looks like setting up. Both follow the device's light or dark setting. The colours MUST NOT be the only sign of the phase, and text MUST stay readable in each.
- **FR-077**: The controls, trays and lists MUST slide in and out, except for someone whose device asks for less movement, and on narrow screens.
- **FR-078**: A dialog that asks nothing, such as the session, the vote history or the list of shortcuts, MUST close with Escape or a press outside it, and has no visible button for that. The keyboard and screen readers MUST still find one.
- **FR-079**: A seat's token MUST show its character's picture large and in the middle, with the character's name along the lower edge. Its size depends only on the size of the circle and the number of seats, and is the same in every phase. Only a traveller's token has its character type's colour. No token shows its alignment: it is in the details, and in the token's name for screen readers when it isn't the usual one. Character tokens are the colour of parchment, by light and by dark. Leaves at its edge say what is known about the character: one on the left if it wakes on the first night, one on the right if it wakes on other nights, and one at the top for each of its reminder tokens. A flower says that it changes the setup. Pressing the top of the token, which shows this when pointed at, MUST mark a death or a return to life, or take back one that isn't announced. A dead player's token has a small shroud over its top, and one marked for execution has a skull. Their character's name is not crossed out.
- **FR-080**: During a vote every token MUST be turned over, on every screen, including the storyteller's. The backs differ for the living, the dead with a vote left, and the dead without one. A hand MUST move fluidly from seat to seat, stopping briefly at each, with a darker hand at the nominator and a smaller one at the nominee. As it passes each token, that token MUST show the running total if they voted, or a cross if not.
- **FR-081**: While the circle is arranged, each seat's name MUST have a cross that removes the seat.
- **FR-082**: A rules pack MAY say, for executions, that the dead vote `once`, `never` or `always`; that when two have the day's most votes `nobody`, the `first` or the `last` of them is to be executed; and how many nominations a player can make and receive in a day before the storyteller is asked, or that there is no limit. It MAY name the two sides, and those names MUST be used wherever a side is named. Without these, the dead have one final vote, a tie is for nobody, each player makes and receives one nomination a day, and the sides are Good and Evil.
- **FR-082**: Every popover, dialog and change of state MUST move in and out gently, except for someone whose device asks for less movement. The night MUST show faint stars behind the circle.
- **FR-083**: The shroud, hands, token backs, leaves, flower, skull and the storytellers' eyes MUST be the project's own drawings.
- **FR-084**: Everyone MUST see the storytellers as tokens of the same size, with a pair of eyes and their name, at the top left of the board. Only the controls move them. On narrow screens they are above the circle.
- **FR-085**: What someone has to know or answer, such as an invitation, a refused action or how long a session stays without a storyteller, MUST be at the bottom left of the screen, in front of everything but a dialog. How long a session stays without a storyteller is only shown once they have been gone for 30 seconds, so that a page that is loaded again doesn't alarm anyone.
- **FR-086**: Until characters are assigned, the phase MUST be called "Between games", by day or at night. Assigning them MUST make it day and call it "Preparing night 1", and the next night is the first. A game MUST NOT start while any seat has no character, and the refusal MUST say how many.
- **FR-087**: The storyteller MUST be able to choose other files at any time, also during a game. The choice MUST say that it ends the game, and then go straight back to setting up, with everyone in their seats.
- **FR-088**: The list of characters MUST show large pictures, and end with the rules pack's footnote, if it has one.

### Key Entities

- **Rules pack**: Describes a game: character types, setup numbers, game sizes and a character library. Many scripts can share one.
- **Character type**: A group of characters with a display name, colour and alignment.
- **Game size**: A named range of player counts with its own setup rules.
- **Script**: The characters available in one game, with a name, author, night order and any extra rules.
- **Character**: A name, character type, ability text, optional image, night reminders and reminder token labels.
- **Session**: Where a storyteller runs games, one at a time. Has a code, an owner and, once chosen, a rules pack and script. It outlasts each game in it, and is deleted when its storyteller stays away.
- **Game**: What is played in a session, with its seats, current phase and nominations.
- **Seat**: A position in the circle, with a player name, first assigned character, current character, alignment, living state, final vote and reminder tokens.
- **Reminder token**: A reminder on a seat, either tied to a character on the script or custom text.
- **Nomination**: The nominator, nominee, type (execution or exile), voters, required number, total and result.
- **Night step**: An entry in the night order, with its reminder text and completion state.
- **Traveller**: A player who can join or leave at any time and can have either alignment.
- **Mutator**: A script entry that changes the rules for everyone and belongs to no player.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A storyteller with a script ready can go from opening the app to a ten-player game with characters assigned in under five minutes.
- **SC-002**: A storyteller can run a complete rehearsal game, from setup to final reveal, using only the board.
- **SC-003**: Reopening after a forced close restores the game with no confirmed change lost, in 20 out of 20 attempts.
- **SC-004**: The storyteller can place a reminder token or mark a death in three taps or fewer.
- **SC-005**: The number of votes needed is correct in every tested case, including odd numbers of living players, deaths and travellers.
- **SC-006**: A content review finds no third-party names, text, art or scripts in the product or its test data.
- **SC-007**: In tests covering every request and command, people who are signed out, other members and admins cannot read or change a session that is not theirs.
- **SC-008**: A new member can go from the front page to a session with the example files in two clicks.

## Assumptions

- The storyteller uses a tablet or laptop. Phone-sized screens work, but are not the main target.
- Players do not connect in this feature. Remote play builds on it and is specified separately.
- Features made only for in-person play are postponed.
- This feature has one storyteller. The game must allow several storytellers to share it later.
- Accounts are built first. Every session, rules pack and script belongs to a signed-in account.
- The owner asked on 2026-12-16 for sessions to come before files. Keeping seats and names when the files change is our choice, because the group is usually the same. Travellers become ordinary players then.
- The owner did not give a limit for creating sessions. It is 20 tries an hour.
- Bringing a dead player back to life at night works the same way as a death: only storytellers see it until it is announced.
- The owner confirmed the voting rules in User Story 5 on 2026-12-16. Only the number of votes needed is taken from them: ties and earlier votes are left to the storyteller.
- Unsupported special features are kept with the script, so later features can use them without another import.
- The return window is 30 seconds. The owner asked for a short window without giving a length.
- The rules pack format is our own and has a version number. The script format is the publicly documented one, so existing scripts work once the storyteller supplies a pack defining their characters.
- A pack's numbers count only seats that are assigned a character, so travellers and mutators are left out.
- `distribute-roles` is documented as sending players their assigned characters. The owner confirmed that the character using it also lets the storyteller choose assignments, so this feature treats it as permission to do so.
- Exile votes do not count towards the daily nomination limits. The owner has not confirmed this.
- There is no timeline of past games. The vote history stays available during the game.
- Sessions are not permanent, by the owner's decision. The 15 minutes are for reloads, dropped connections and short breaks.
- The storyteller applies every ability. The system never acts on ability text.
