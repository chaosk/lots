# Quickstart: Checking Remote Sessions

Set up LOTS as in the
[accounts quickstart](../001-accounts/quickstart.md). `scripts/check` runs every automated check.

Use separate browser profiles: a storyteller (S), players (P1 to P5) and a spectator (W). P5 starts
without an account. Use the files in `content/example/`.

1. **Share the session's address.** P5 opens it signed out, learns nothing about the game, signs up
   by email and arrives in the session.
2. **Sit down.** P1 to P5 take seats. P1 and W choose the same empty seat at once: one gets it.
3. **Assign characters.** No player's screen changes. **Send out the characters.** Each player sees only their own.
4. **Change P1's character on the board.** With the browser's network tools open, P1 receives nothing.
5. **Mark P2 dead at night.** Nobody else receives anything. Announce it by day: everyone sees it.
6. **Run a vote** on P3. It starts with P4 and ends with P3. Change a choice before and after the
   pointer passes. Pause, resume and restart it.
7. **Nominate a traveller.** The vote looks different and spends no final votes.
8. **Reload P1's page** during a vote. They are back in their seat within 3 seconds.
9. **Close P4's browser** for over 3 minutes. W takes the seat, sees a blank screen and no longer
   sees the spectator chat.
10. **Add notes** as P1 on two seats, and move one of those seats on the board. The notes move too.
    Open the session as P1 on a phone: the notes are there.
11. **Invite P5** to be a storyteller. Both boards stay in step. S steps down and sees only public
    information. P5 cannot step down.
12. **Restart the server during a vote.** Everyone reconnects, and the vote is paused where it was.
13. **Reveal** two characters, cancel, then reveal everyone and the winner. Nobody receives the winner early.
14. **Start another game.** Everyone keeps their place, and all notes are gone.
15. **Remove P3**, who cannot return until let back in. **Change the code**:
    the old one looks like a wrong one, and everyone here stays.
16. **Close every storyteller's page.** The others see how long is left. Return within 15 minutes: the
    game carries on. Stay away longer: the others are taken out and told that no storyteller came back,
    and the code looks like a wrong one.
17. **Ask to see the board** as W. S agrees: W sees the board live, can change nothing and cannot sit
    down. S withdraws it: W sees only public information.
18. **Wait 5 minutes** after a spectator message. It disappears for spectators, and S can still read it.
19. **Write as P1** to everyone, to P2 beside them and to the storyteller. P3 reads only the first, and
    sees an envelope pass from P1 to P2. S reads all three. P1 has no way to write to P3.

Expected behaviour is defined in [spec.md](spec.md) and [data-model.md](data-model.md).
