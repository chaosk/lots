# Quickstart: Checking Night Communication

These steps describe the finished feature. Nothing is built yet. Start a session with a storyteller (S),
four players (P1 to P4) and a spectator (W), as in the
[remote sessions quickstart](../003-remote-sessions/quickstart.md).

1. **By day**, sending is not available. Begin the night.
2. **Write to P1** with a phrase, a number and a character. The preview matches what P1 sees. Nobody else
   receives anything, which the browser's network tools confirm.
3. **P1 opens it.** S sees that it was opened. P1's own screen and the board have not changed.
4. **P1 replies** with two players, closes the message, reopens it and replies again. S sees both in order.
5. **Choose the preset for characters not in play.** The bluffs are filled in. Change one and send it.
6. **Write to P2 and P3** together. Neither can tell. Both reply, and only S sees both.
7. **Disconnect P4**, write to them and reconnect. The message is waiting.
8. **Send a board copy** to P4 with one marker removed and one character changed. Change the real board. The
   copy stays the same and does not show that anything was removed.
9. **End the night** with a message unopened. S is told and continues. The messages are gone for players.
10. **Go back** within 30 seconds: they return. Go on to the next night: the earlier ones are gone for
    players, and S finds them in the history.
11. **Give W access to the board.** W can read the messages and cannot send any.
12. **Restart the server at night.** Nothing is lost.

Expected behaviour is defined in [spec.md](spec.md) and [data-model.md](data-model.md).
