# Quickstart: Checking the Storyteller Board

## Setup

Set up and start LOTS as described in the [accounts quickstart](../001-accounts/quickstart.md), then
sign in. `scripts/check` runs every automated check.

## Rehearsal

Use a new account and the files in `content/example/`.

1. **Create a session** without touching the code. It opens without files. Choose "Use the example",
   then delete the session. Create another: it starts with the example files and says so.
2. **Change the files** inside the session: import the example pack and script from the device, then a
   script with an unknown ID, a duplicate and an undefined character type. All three problems are listed and
   nothing is saved. Characters show the right character types and colours.
3. **Seat eight players.** With the circle's controls (1) open, add seats, and select each to name it. Drop
   one seat on the bottom of another (they swap), one on the top of another (it sits after them), and
   shuffle. Open another part of the controls and confirm that dragging does nothing.
4. **Choose characters** (5) with the wrong number. All characters are in view at once, by name. Assigning
   them is refused with a reason. Fix it and assign them: the circle comes back, with everyone's character,
   and a tray for the bluffs opens on its left. Select a place in it: the characters in play can't be chosen. Choose two.
5. **Add the mutator** (4) that allows chosen assignments, choose two players' characters and assign
   again. Those two
   stay, and the rest are random.
6. **Read the pair rules.** The characters sheet (C) lists three, after the characters, whichever characters are
   chosen. Choosing the Mapmaker and the Gull Feeder shows nothing more, in setup or later in either player's details.
7. **Run the first night.** The order matches the files. Add a character reminder token and a custom one.
8. **Run a day** with votes of 4, 4 and 5 among eight living players. Nothing is
   suggested. The vote history at the top lists all three, each with enough votes.
9. **Add a seat and choose a traveller character in it**, then nominate them. The vote history calls it an
   exile and no final vote is spent.
10. **Mark two deaths at night** and remove one. Start the day: nothing is announced until you
   select the other. Mark a death by day: it shows at once.
11. **Go to day and straight back to night.** It is the same night. Wait 30 seconds by day
   before going to night, and it is the next one. The colours follow each time.
12. **Stop the server during an open vote**, restart it and reload. Nothing confirmed is lost.
13. **End the game** (G) and say who won. The reveal starts. Cancel it, start again and finish. The circle is back, with every character and the winning side.
14. **Open the session's address from another account**, then from an admin's, then one with a code
    that no session has. All three look the same. Create a session with the first session's code: it
    is taken, and what you typed stays.
15. **Sign out in a second tab** while the board is open. The board closes within five seconds.
16. **Choose other files** during a game. The app asks first. The session keeps its code, and the
    players keep their seats and names.

Expected behaviour is defined in [spec.md](spec.md) and [data-model.md](data-model.md).
