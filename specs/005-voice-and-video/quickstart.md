# Quickstart: Checking Voice and Video

Start LOTS with its voice server (`scripts/dev`, with the voice settings of `.env.example`) and a session with a
storyteller (S), four players (P1 to P4) and a spectator (W), as in the
[remote sessions quickstart](../003-remote-sessions/quickstart.md). Use headphones or separate rooms.

1. **Enter.** Everyone hears the main circle. No microphone or camera is on.
2. **Turn on a microphone.** The check shows its level before anyone else hears it. Then others see who speaks.
3. **Turn on two cameras.** They appear at their seats. P1 turns P2 down, and nobody else notices.
4. **By day**, P1 goes to a location. P2 invites P3, who accepts. Neither group hears the other or the circle.
5. **P4 asks to join** P2 and P3. Either lets them in. A request left alone disappears after 30 seconds.
6. **S enters the chat** and is shown there. **W enters** and shows only as the eye, then follows P2 to a location.
7. **S calls everyone back.** All see and hear it. Nobody moves.
8. **S starts a nomination.** Everyone is in the main circle and cannot leave until it is closed or cancelled.
9. **Begin the night** with people in different places. All are back, and every camera is off.
10. **P1 asks for a storyteller.** Only S sees it. They talk with cameras on. P2 and W see and hear nothing
    unusual, and their browsers' network tools show nothing new.
11. **End the night** during the chat. S is warned. The chat ends, then the day begins, and cameras return.
12. **S mutes P3**, who can turn the microphone on again. S removes P4, whose sound stops at once.
13. **Open the session on P1's phone.** Sound moves there when it is used, without an echo.
14. **Stop the voice server** during a vote. The vote goes on and the session says that voice is missing. Start it: sound
    returns by itself.

`e2e/tests/voice/` does most of this with made-up microphones and a real voice server:
`npx playwright test --project=voice` in `e2e/`.

Expected behaviour is defined in [spec.md](spec.md) and [data-model.md](data-model.md).
