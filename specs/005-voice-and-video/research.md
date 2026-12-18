# Research: Voice and Video

Decisions from features 001 to 004 still apply. The numbers come from a trial on 2026-12-16, outside this
repository, with LiveKit server 1.14.1, its browser library 2.26.3 and its Rust library 0.12.1.

## The trial

One small adapter in JavaScript turned LiveKit into a few calls. Rust in the browser made every
decision, and a Rust server handed out passes and gave LiveKit its orders.

| Question | Answer |
|---|---|
| Can Rust drive it? | Yes. Sound passed both ways in Chromium 160, Firefox 162 and WebKit 27.2 |
| How long does moving take? | Hearing the new place: usually 0.1-0.2 s on one computer, 0.7-0.9 s with 100 ms added to each round trip. Being heard there: 0.2-0.25 s and 1.0-1.1 s. The slowest of 120 moves took 1.2 s |
| How late is a voice? | 64-105 ms on one computer, 183-217 ms with the added delay. Microphone and speaker hardware not included |
| Does a night chat leave a trace? | Not with the design below. A simpler one does |
| Who enforces the rules? | LiveKit's server, also against a modified browser. See "Passes" |
| Is one server enough? | A session with 23 voices, 12 cameras and 72 listeners used under 2 of 10 processor cores and 0.75 GB of memory, and sent 120-150 Mbit/s, with every voice sounding all the time. A browser in that session received all 23 voices, and all 12 pictures when they were on screen |
| What if LiveKit restarts? | Browsers notice within 0.4 s and stop trying after 2 s. Sound returned 0.2 s after the conversation was opened again |

**Not tried**: real microphones and voices, real Safari, iPhone and Android, networks that lose packets or
block UDP, and our page's security policy.

## Conversations

- **Decision**: Each conversation is its own LiveKit room with a random name. LOTS opens it just before
  the first person enters and closes it after the last one leaves. LiveKit opens none by itself.
- **Rationale**: LiveKit sends sound and pictures only within a room, so FR-004 does not depend on our
  own filtering.
- **Alternatives considered**: One LiveKit room per game, choosing who receives what. LiveKit tells
  everyone in a room about every microphone and camera in it, so each private chat would show.
  LiveKit's own order to move someone between rooms was not tried, because moving is fast enough without it.

## Night chats

- **Decision**: Both people stay connected to the main circle and open a second connection for the chat.
  Their microphone feeds two outputs. The circle's output carries exact silence for as long as the chat lasts.
  They stop hearing the circle by turning it down on their own device only.
- **Decision**: At night, everyone's output to the main circle passes a gate that turns room noise into
  exact silence between words.
- **Rationale**: The trial recorded everything that a bystander's browser received.

| How it was done | What a bystander receives during the chat |
|---|---|
| Leaving the circle for the chat | Several messages that name the person |
| Second connection, no gate | No messages, but 5.5 sound packets a second instead of 50. A modified browser can see that |
| Second connection, with the gate | The same messages, packet sizes, rate and timing as from a person sitting quietly. Also while talking aloud in the chat, with a camera, over a 1 Mbit connection |

- **Never at night**: muting, unpublishing or changing permissions in the main circle for one person, or
  changing what one person receives from it. LiveKit reports these to others.
- **Limit**: A person whose room is so loud that the gate stays open falls silent when a chat begins, as they
  would when muting themselves. The microphone check sets the gate above the noise in their room.
- **Alternatives considered**: Muting in the circle (everyone is told); sending recorded room noise (hard
  to make convincing, and it keeps a recording of someone's home).

## Passes

- **Decision**: A pass lets one person enter one conversation within 60 seconds, and only listen. When the
  browser says it has arrived, LOTS allows the microphone and camera that the person's part may use.
- **Rationale**: LiveKit renews passes for 10 minutes, and a pass from before a change still worked. With
  listening passes, an old one can never be used to speak or show a camera.

| Rule | What the trial showed |
|---|---|
| Spectators cannot send | A modified browser's sound was not accepted. Nobody else's browser was told that a spectator was there |
| Cameras off at night | Stopped by the server after 0.14 s, while sound went on. Turning one on again failed |
| Losing a seat | Everything stopped after 0.15 s |
| Mute by a storyteller | Took 0.4 s. The server refused to unmute. The person could |
| Removal | Out after 0.14 s. Without revoking, the old pass let them back in. With it, both the old and the renewed pass were refused |
| A second device | The first is disconnected and told why |

- **Cost**: Allowing to speak took another 0.14 s on one computer. The moving times above don't include it.
- **Revoking**: LiveKit's `token_revocation` setting must be on. Its times are whole seconds, so a pass
  issued in the same second as a removal still worked. Removals for good therefore revoke up to the
  next second. That last detail is still to be tested.

## Who is where

- **Decision**: LOTS decides where everyone is and saves it with the session. LiveKit follows. Screens show
  LOTS's answer, never LiveKit's list of people.
- **Rationale**: The rules can be tested without sound. A restart of either server loses nothing, and LOTS
  can leave out what someone may not know.
- **Alternatives considered**: Asking LiveKit who is in each room (it does not know about night chats being
  secret, and is late).

## Orders to LiveKit

- **Decision**: The session's task never waits for LiveKit. It puts orders in a line for that session, and a worker
  carries them out in sequence. Orders that stop someone are repeated until they work.
- **Exception**: Ending a night with a chat open waits for the chat to close, for one second at most.
- **Rationale**: A slow or missing LiveKit must not delay a vote (FR-006).

## Libraries

- **Browser**: LiveKit's own library (Apache 2.0) behind our adapter, bundled into one file of 600 KB, 164 KB
  compressed. Browsers load it on entering a session.
- **Server**: Our own calls, inside one module. LOTS needs four requests and signs the passes itself, with libraries
  that it already had.
- **Alternatives considered**: LiveKit's Rust library, which brings a second version of the HTTP library that LOTS
  uses. LiveKit's browser library from a public CDN (another company would see every visitor).

## Network addresses

- **Decision**: Browsers connect only to LOTS's own LiveKit, and are given no other servers.
- **Rationale**: Nobody's address reaches another player. By default, LiveKit also sends browsers to
  Google and Twilio to look up their address. The trial worked without that in all three browsers.

## Sound in the page

- **Decision**: The microphone goes through the browser's audio system, which makes the two outputs, the
  gate and the volume for each person.
- **Rationale**: One way for all browsers. iPhones ignore the volume of ordinary media elements.
- **Starting**: Browsers may hold back sound until the first tap. Then the page shows one large button,
  "Hear the others".

## Testing

- **Decision**: Rules and views are tested with a stand-in for LiveKit that records its orders. A smaller set uses
  a real LiveKit, including the night recording from the trial.
- **Browsers**: On a Mac, only Chromium accepts sound from a server on the same computer. `scripts/check` therefore
  uses Chromium alone. Firefox and WebKit can run the same tests in a container beside LiveKit.
- **Safari**: Without a press just before, its engine waits with all sound until a microphone is open. The page
  therefore never waits for sound before it asks for the microphone.
