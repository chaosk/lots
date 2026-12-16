# Feature Specification: Storyteller Board

**Feature Branch**: `002-storyteller-board`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "A legally distinct, content-free tool for running hidden-role social deduction games. This first feature is the storyteller's private board, which remote play will build on. Content comes from two JSON files: a rules pack describing the game, and a script in the publicly documented format."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Import a rules pack and a script (Priority: P1)

The storyteller imports two files. The rules pack describes the game: its teams, setup numbers, game sizes and a library of roles. The script picks the roles for one game and can add its own.

**Why this priority**: LOTS has no game content built in, so nothing works without these.

**Independent Test**: Import an invented rules pack, then a script that mixes roles from the pack with one defined in the script, and check the resulting role list.

**Acceptance Scenarios**:

1. **Given** a valid rules pack, **When** the storyteller imports it, **Then** its teams, setup numbers, game sizes and roles are available to scripts.
2. **Given** a chosen rules pack, **When** the storyteller imports a script that lists roles by ID only, **Then** each role's details come from the pack.
3. **Given** a script that fully defines a role, **When** the storyteller imports it, **Then** that role is used without needing the pack, and replaces a pack role with the same ID for that script only.
4. **Given** a script with an ID that neither file defines, **When** the storyteller imports it, **Then** the import is refused and every unknown ID is listed.
5. **Given** either file has several errors, **When** the storyteller imports it, **Then** all errors are listed together, each naming the entry and field.
6. **Given** a file using features LOTS does not support yet, **When** the storyteller imports it, **Then** the import succeeds and the unsupported features are listed.
7. **Given** a game in progress, **When** the storyteller changes its rules pack or script, **Then** the app warns that this clears the game, and does so only if the storyteller confirms.

---

### User Story 2 - Seat players and deal roles (Priority: P1)

The storyteller enters players in seating order, picks the roles in play and deals them.

**Why this priority**: This is the minimum needed to start a game.

**Independent Test**: Set up a game for eight people and confirm every seat has one role from the chosen set.

**Acceptance Scenarios**:

1. **Given** circle editing is off, **When** the storyteller drags or taps a seat, **Then** no seat is added, removed or moved.
2. **Given** circle editing is on, **When** the storyteller adds, removes or renames a seat, **Then** the circle updates and other seats keep their state.
3. **Given** circle editing is on, **When** the storyteller drags a seat onto another or between two others, **Then** the two swap places, or the seat moves there.
4. **Given** a seat with a role, markers and a final vote, **When** it is moved or swapped, **Then** everything attached to it moves with it.
5. **Given** circle editing is on, **When** the storyteller chooses to clear all seats and confirms, **Then** every seat and everything attached to it is removed, leaving an empty circle.
6. **Given** a player count, **When** the storyteller picks roles, **Then** the app hints at the number for each team given in the rules pack, and allows any mix.
7. **Given** the number of chosen roles differs from the number of seats that need one, **When** the storyteller tries to deal, **Then** the app explains the difference and does not deal.
8. **Given** the numbers match, **When** the storyteller deals, **Then** every seat receives one chosen role at random.
9. **Given** a mutator with the `distribute-roles` feature is in play, **When** the storyteller assigns roles to some or all seats, **Then** those seats keep them and the rest are dealt at random.
10. **Given** no such mutator is in play, **When** the storyteller sets up the game, **Then** roles can only be dealt at random.
11. **Given** the rules pack sets a number of bluffs for this game size, **When** roles are dealt, **Then** the storyteller is asked to choose that many good roles that are not in play.
12. **Given** the rules pack sets no bluffs for this game size, **When** roles are dealt, **Then** the app does not ask for any.
13. **Given** circle editing is on, **When** the storyteller shuffles the seats, **Then** everyone lands in a random place, and everything attached to each seat moves with it. After setup, the app asks for confirmation first.
14. **Given** the player count matches a named game size in the rules pack, **When** the storyteller sets up the game, **Then** the app shows the size's name.

---

### User Story 3 - Run the night (Priority: P1)

The storyteller follows the night order, marks deaths and places markers.

**Why this priority**: Tracking the night is the hardest part of running a game by hand.

**Independent Test**: Run a first night and a later night and compare the steps with the file's night order.

**Acceptance Scenarios**:

1. **Given** the first night begins, **When** the storyteller opens the night order, **Then** it shows the first-night steps for roles in play, in the file's order, with their reminder text.
2. **Given** a later night begins, **When** the storyteller opens the night order, **Then** it shows the later-night steps instead.
3. **Given** a role's player is dead, **When** the list is shown, **Then** the step stays visible and is clearly marked as belonging to a dead player.
4. **Given** a seat, **When** the storyteller adds a marker, **Then** they can pick one belonging to any role on the script, whether or not that role is in play, or write a custom one with any text.
5. **Given** a marker on a seat, **When** the phase changes or the role it came from leaves play, **Then** it stays until the storyteller removes it.

---

### User Story 4 - Mark and announce deaths (Priority: P1)

The storyteller marks deaths at night without players knowing, then shows them when the day begins.

**Why this priority**: Showing a death too early spoils the night. Forgetting one spoils the day.

**Independent Test**: Mark two deaths at night, remove one, start the day and announce the other.

**Acceptance Scenarios**:

1. **Given** it is night, **When** the storyteller marks a living player as dead, **Then** the board clearly shows an unannounced death, and the player still counts as living for everyone else.
2. **Given** a death was just marked at night, **When** the storyteller wants to record the cause, **Then** a shortcut offers the death reminders of roles on the script, and they can skip it.
3. **Given** an unannounced death, **When** the storyteller removes the mark, **Then** the player is living and nothing was ever shown.
4. **Given** the day begins with unannounced deaths, **When** the storyteller selects one again, **Then** that death is shown to everyone.
5. **Given** the day begins with unannounced deaths, **When** the storyteller does nothing, **Then** they stay marked on the board and are not announced automatically.
6. **Given** it is day, **When** the storyteller marks a living player as dead, **Then** it is shown to everyone straight away.

---

### User Story 5 - Run the day (Priority: P2)

The storyteller records nominations, votes, executions and deaths. The app counts votes and hints at the result, but the storyteller decides it.

**Why this priority**: Storytellers can count by hand, but mistakes here decide games.

**Independent Test**: Record a day with several nominations, including a tie, and check who is on the block.

**Acceptance Scenarios**:

1. **Given** a nomination, **When** the storyteller records the nominator, nominee and voters, **Then** the app shows the total and the number required.
2. **Given** a vote reaches at least half the living players and beats every earlier vote that day, **When** it closes, **Then** the app hints that the nominee would be on the block, and nothing changes until the storyteller puts them there.
3. **Given** someone is on the block, **When** a later vote equals their total, **Then** the app hints that the tie would clear the block, and nothing changes until the storyteller clears it.
4. **Given** a dead player has used their final vote, **When** the storyteller records another vote for them, **Then** the app warns and lets the storyteller override.
5. **Given** a player has already nominated, or been nominated, that day, **When** it happens again, **Then** the app warns and lets the storyteller override.
6. **Given** any hint, **When** the storyteller does something different or ignores it, **Then** the app accepts that without asking for confirmation.
7. **Given** a running countdown, **When** the storyteller pauses, extends or stops it, **Then** the remaining time changes to match, and reaching zero changes nothing else in the game.
8. **Given** an execution is recorded, **When** the storyteller confirms, **Then** the app asks separately whether the player dies.

---

### User Story 6 - Correct, resume and review (Priority: P2)

The storyteller can cancel certain actions, correct the board, resume after an interruption and review the game at the end. There is no general undo.

**Why this priority**: Losing a game two hours in is worse than not using the app.

**Independent Test**: Close the app mid-vote, reopen it and confirm that the game is unchanged.

**Acceptance Scenarios**:

1. **Given** a vote that has not finished, **When** the storyteller cancels it, **Then** it has no effect and no final votes are used.
2. **Given** a phase began within the return window, **When** the storyteller goes back, **Then** the previous phase resumes as they left it, including its ticked night steps and votes. Changes made to players since are kept.
3. **Given** the return window has passed, **When** the storyteller looks for a way back, **Then** the option is no longer offered.
4. **Given** the final reveal has started but not finished, **When** the storyteller cancels it at any point, **Then** the game continues as before.
5. **Given** a game in progress, **When** the app closes unexpectedly and reopens, **Then** the storyteller can resume with no confirmed change lost.
6. **Given** the storyteller starts the final reveal, **When** it opens, **Then** they first choose which side won, and that choice stays hidden until they reveal it.
7. **Given** the winning side is chosen, **When** the storyteller selects a seat, **Then** that seat's role is revealed, in any order the storyteller likes.
8. **Given** the reveal is open, **When** the storyteller reveals the winner, **Then** the winning side is shown, whether or not every role has been revealed.
9. **Given** the storyteller finishes the reveal, **When** the game ends, **Then** the app shows every player's role and which side won.

---

### User Story 7 - Travellers, mutators and other changes (Priority: P2)

Travellers come and go during a game. The storyteller can also add mutators, swap roles and change a player's alignment.

**Why this priority**: Travellers let people arrive late or leave early without spoiling the game.

**Independent Test**: Seat a traveller mid-game, exile another, remove one, and check the circle, vote hints and nomination history each time.

**Acceptance Scenarios**:

1. **Given** a game that is being set up or is in progress, **When** the storyteller seats a traveller, **Then** they join at the chosen place in the circle, and other seats keep their state.
2. **Given** a traveller, **When** the storyteller sets their alignment, **Then** they can be good or evil, whatever their role.
3. **Given** a traveller leaves at any point, **When** the storyteller removes them, **Then** the circle closes up, vote hints use the new player count, and the nomination history still shows them.
4. **Given** a nomination, **When** the nominee is a traveller, **Then** it is recorded as an exile vote, not an execution vote.
5. **Given** an exile vote, **When** votes are counted, **Then** everyone in the circle may vote, living or dead, no final votes are used, and the hint requires at least half of everyone in the circle.
6. **Given** an exile vote finishes, **When** the storyteller looks at who is on the block, **Then** nothing has changed there.
7. **Given** a day with both kinds of vote, **When** the storyteller opens the nomination history, **Then** exile votes are clearly marked and show their own required number.
8. **Given** a script or rules pack with mutators of more than one type, **When** the storyteller adds them, **Then** they appear outside the circle, grouped by type, and do not count as players.
9. **Given** a seat, **When** the storyteller changes its role, alignment or living state, **Then** each can be changed independently, and the role first dealt to that seat stays on record.

### Edge Cases

- **Duplicate role IDs in one file, or teams the rules pack does not define**: the file is refused and each problem is listed.
- **Overlapping game sizes, or team numbers that do not add up to the player count**: the rules pack is refused and each problem is listed.
- **Missing night position**: the role has no night step. It can still act whenever the storyteller chooses.
- **Equal night positions**: steps follow their order in the file.
- **Missing or failed image**: a plain token shows the role's name and team colour. The game never waits for an image.
- **Markup in imported text**: it appears as ordinary characters and is never run.
- **Two seats with the same role**: allowed when the storyteller changes a seat's role. Each seat has its own night step.
- **Circle editing during a vote**: it is unavailable until the vote finishes or is cancelled.
- **A player leaves during a vote**: the vote continues, and the storyteller can change or cancel it.
- **More players than the rules pack has numbers for**: no team hint is shown. The app suggests seating the extra players as travellers.
- **The storyteller is signed out, blocked or deletes their account with a board open**: the board closes within five seconds and nothing more can be changed. After a sign-out or a block, the saved game is kept for the 15 minutes in FR-044.
- **Several unfinished games**: each is saved separately, and the storyteller chooses which to resume.

## Requirements *(mandatory)*

### Functional Requirements

**Rules packs and scripts**

- **FR-001**: The storyteller MUST be able to import rules packs and scripts from the device or by pasting their text, and choose one of each for a game.
- **FR-002**: The system MUST accept scripts in the publicly documented format, including file information, night order, roles listed by ID and full role definitions.
- **FR-003**: The system MUST look up each role in the script first, then in the rules pack. It MUST refuse scripts with roles found in neither, and MUST NOT supply missing content itself.
- **FR-004**: The system MUST report all import errors at once, naming the entry and field.
- **FR-005**: The system MUST display imported text as plain text.
- **FR-006**: The system MUST NOT include third-party content. It MUST include one small, original example rules pack and script, and make clear that the storyteller is responsible for imported content.

**Setup**

- **FR-007**: The storyteller MUST be able to seat 5 to 20 players in an ordered circle.
- **FR-008**: The system MUST hint at the number of roles per team given in the rules pack for the player count. The hint MUST NOT block any mix. If the pack has no numbers for that count, no hint is shown.
- **FR-009**: The storyteller MUST be able to deal the chosen roles at random. Assigning roles to specific seats before the deal MUST be possible only while a mutator that allows it is in play.
- **FR-010**: The storyteller MUST be able to record as many bluffs as the rules pack sets for the game size. Bluffs are good roles that are not in play.

**Running the game**

- **FR-011**: The system MUST track the current phase and the day or night number.
- **FR-012**: The system MUST build the night order from the script and the roles in play, and let the storyteller tick off finished steps. It is a guide only, and the ticks are cleared each night.
- **FR-013**: The storyteller MUST be able to attach, move and remove markers. Markers are either tied to a role on the script or custom text. Role markers MUST show which role they belong to.
- **FR-014**: The system MUST record nominations, voters, totals, executions, exiles, deaths and returns to life. Every nomination of a traveller MUST be recorded as an exile vote and look different in the nomination history.
- **FR-015**: The system MUST show the storyteller a hint with the usual number of votes required and the likely result. It MUST NOT put anyone on the block, clear the block, execute or exile anyone by itself.
- **FR-016**: The system MUST track each dead player's final vote, and let the storyteller restore it.
- **FR-017**: The system MUST provide a countdown timer that the storyteller can start, pause and extend.
- **FR-018**: The storyteller MUST be able to ignore every hint and override every rule warning.

**Recovery**

- **FR-019**: The storyteller MUST be able to cancel an unfinished vote, cancel an unfinished final reveal, and return to the previous phase within a short window. The system does not provide a general undo.
- **FR-020**: The system MUST save every confirmed change and offer to resume unfinished games until they are removed under FR-044.
- **FR-021**: The storyteller MUST be able to delete saved games, rules packs and scripts.
- **FR-022**: The storyteller MUST be able to add and remove mutators defined in the script or rules pack. A mutator allows chosen assignments when its entry has the `distribute-roles` feature, whatever its name.
- **FR-023**: Changing the rules pack or script MUST clear the current game, after the storyteller confirms.
- **FR-024**: The storyteller MUST be able to correct a seat's role, alignment, living state, final vote and markers directly at any time. Living state changed at night follows FR-034.
- **FR-025**: A rules pack MUST be able to define:
  - its name, author and version
  - teams, each with an ID, display name, colour, kind (ordinary players, travellers or mutators), and side for ordinary teams. A pack can have several teams of one kind
  - the number of roles per team for each player count
  - named game sizes, each with a range of player counts, and the number of bluffs
  - the share of votes needed for an execution and for an exile, and whether each counts living players or everyone
  - a library of roles, written the same way as roles in a script
- **FR-026**: Team names, setup numbers, game-size rules and vote requirements MUST come from the rules pack and MUST NOT be built into the system.
- **FR-027**: A game MUST keep using the exact rules pack and script it started with, even if the saved originals are edited or deleted.
- **FR-028**: The storyteller MUST be able to seat or remove a traveller at any time, before or during a game, and set their alignment separately from their role.
- **FR-029**: Exile votes MUST NOT use final votes, affect who is on the block, or count towards the daily nomination limits.
- **FR-030**: The system MUST keep the role each player was first dealt separate from their current role and alignment. Changing the current ones MUST NOT change that record.
- **FR-031**: The storyteller MUST be able to switch circle editing on and off. While it is on, they can add, remove and rename seats, clear all seats, shuffle the seats into a random order, and drag seats to move or swap them.
- **FR-032**: Everything attached to a seat MUST move with it, including its role, alignment, living state, final vote and markers.
- **FR-033**: The system MUST provide a final reveal in which the storyteller chooses the winning side, reveals roles one seat at a time, reveals the winner when they choose, and can cancel until it is finished.
- **FR-034**: A death marked at night MUST be visible only to storytellers until one of them announces it by day. A death marked by day MUST be shown to everyone at once.
- **FR-035**: The system MUST clearly show unannounced deaths on the board, and MUST NOT announce them by itself.
- **FR-036**: After marking a death at night, the storyteller MUST be offered a shortcut to add a death reminder. The rules pack sets which reminder labels count as death reminders.
- **FR-037**: Vote hints and the night order MUST treat a player with an unannounced death as living, and the night order MUST show the mark beside their step.

**Who can do what**

- **FR-038**: Only a signed-in member who has chosen a display name MUST be able to import files or start, open or change games.
- **FR-039**: The member who starts a game is its storyteller, and in this feature the only person with access to it. Rules packs, scripts and games MUST be listed, opened, changed and deleted only by the member they belong to.
- **FR-040**: Asking for someone else's game, rules pack or script MUST give the same answer as asking for one that does not exist.
- **FR-041**: LOTS admins MUST NOT get any extra access to other members' games, rules packs or scripts.
- **FR-042**: The system MUST check every command against the person's part in that game, not only when the board opens. Storyteller is the only part in this feature. Later features add others.
- **FR-043**: Signing out, being blocked or deleting the account MUST close that person's open boards within five seconds, and no later command from them may take effect.

**Keeping games**

- **FR-044**: Games are temporary. The system MUST delete a game and everything in it once its storyteller has been gone for 15 minutes. Closing the page and losing the connection count the same. A server restart MUST NOT reset a countdown that is already running. If a storyteller was connected until the restart, the countdown starts then. Either way, storytellers MUST get at least one minute after the restart to return. Rules packs and scripts stay in the member's library.

### Key Entities

- **Rules pack**: Describes a game: teams, setup numbers, game sizes and a role library. Many scripts can share one.
- **Team**: A group of roles with a display name, colour and alignment.
- **Game size**: A named range of player counts with its own setup rules.
- **Script**: The roles available in one game, with a name, author, night order and any extra rules.
- **Role**: A name, team, ability text, optional image, night reminders and marker labels.
- **Game**: One session, with its script, seats, current phase and nominations.
- **Seat**: A position in the circle, with a player name, dealt role, current role, alignment, living state, final vote and markers.
- **Marker**: A reminder on a seat, either tied to a role on the script or custom text.
- **Nomination**: The nominator, nominee, type (execution or exile), voters, required number, total and result.
- **Night step**: An entry in the night order, with its reminder text and completion state.
- **Traveller**: A player who can join or leave at any time and can have either alignment.
- **Mutator**: A script entry that changes the rules for everyone and belongs to no player.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A storyteller with a script ready can go from opening the app to a dealt ten-player game in under five minutes.
- **SC-002**: A storyteller can run a complete rehearsal game, from setup to final reveal, using only the board.
- **SC-003**: Reopening after a forced close restores the game with no confirmed change lost, in 20 out of 20 attempts.
- **SC-004**: The storyteller can place a marker or mark a death in three taps or fewer.
- **SC-005**: The vote hint is correct under the usual rules in every tested case, including ties, odd numbers of living players and spent final votes.
- **SC-006**: A content review finds no third-party names, text, art or scripts in the product or its test data.
- **SC-007**: In tests covering every request and command, people who are signed out, other members and admins cannot read or change a game that is not theirs.

## Assumptions

- The storyteller uses a tablet or laptop. Phone-sized screens work, but are not the main target.
- Players do not connect in this feature. Remote play builds on it and is specified separately.
- Features made only for in-person play are postponed.
- This feature has one storyteller. The game must allow several storytellers to share it later.
- Accounts are built first. Every game, rules pack and script belongs to a signed-in account.
- Bringing a dead player back to life at night works the same way as a death: only storytellers see it until it is announced.
- The owner confirmed the voting rules in User Story 5 on 2026-12-16. They are used only for hints to the storyteller.
- Unsupported special features are kept with the script, so later features can use them without another import.
- The return window is 30 seconds. The owner asked for a short window without giving a length.
- The rules pack format is our own and has a version number. The script format is the publicly documented one, so existing scripts work once the storyteller supplies a pack defining their roles.
- A pack's numbers count only seats dealt a role, so travellers and mutators are left out.
- `distribute-roles` is documented as sending players their assigned roles. The owner confirmed that the role using it also lets the storyteller choose assignments, so this feature treats it as permission to do so.
- Exile votes do not count towards the daily nomination limits. The owner has not confirmed this.
- There is no timeline of past games. The nomination history stays available during the game.
- Games are not permanent, by the owner's decision. The 15 minutes are for reloads, dropped connections and short breaks.
- The storyteller applies every ability. The system never acts on ability text.
