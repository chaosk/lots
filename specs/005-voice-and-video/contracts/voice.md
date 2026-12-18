# Contract: Voice and Video

Extends [sessions](../../003-remote-sessions/contracts/sessions.md). Views gain the fields in
[data-model.md](../data-model.md).

## Commands

| Who | Command | Contents |
|---|---|---|
| Anyone in the session | `goTo` | A conversation: the main circle, a location, or, for storytellers and spectators, a chat |
| Player, storyteller | `inviteToChat` | Account ID. By day |
| Player | `askToJoin` | Conversation ID |
| Player | `askForStoryteller` | At night |
| Storyteller | `askToChat` | Account ID of a player. At night |
| Whoever received it | `answerRequest` | Request ID, yes or no |
| Sender | `withdrawRequest` | Request ID |
| Anyone in a night chat | `leaveNightChat` | |
| Storyteller | `joinNightChat` | Conversation ID |
| Storyteller | `callBack` | Sends the signal. Moves nobody |
| Storyteller | `addLocation`, `renameLocation`, `removeLocation` | |
| Storyteller | `muteVoice` | Account ID |
| Whoever was muted | `speakAgain` | Sent when they turn their microphone on |
| Spectator, storyteller | `follow`, `stopFollowing` | Account ID of a player |

| Refusal | When |
|---|---|
| `nomination_open` | Leaving the main circle during a nomination |
| `only_by_day`, `only_at_night` | |
| `no_such_conversation` | It has ended, never existed, or may not be known to this person |
| `no_such_request` | Expired, answered, or not theirs |
| `too_many_locations` | |

Ending the night with a night chat open returns a warning to the storyteller, who can acknowledge it.

## Messages on the live connection

**Server to browser**, only to the page that has the person's sound:

```json
{ "type": "voice", "state": "working", "here": { "conversation": "…", "url": "wss://…", "pass": "…" }, "aside": null }
```

`aside` is the night chat. A message arrives whenever any of this changes.

| `state` | Meaning |
|---|---|
| `working` | |
| `missing` | LiveKit doesn't answer |
| `elsewhere` | Another page of the same person has the sound |

When a storyteller last called everyone back, and what became of a request (`no_answer`, `declined` or `ended`), are in
the view. LiveKit tells the browser what it may send.

**Browser to server**

Such as `{ "voice": "arrived", "conversation": "…" }`.

| `voice` | Purpose |
|---|---|
| `here` | This page takes the person's sound. Sent when the page opens, and when they press "Use it here" |
| `arrived` | It is connected to this conversation. LOTS then allows sending |
| `lost` | LiveKit let go. LOTS opens the conversation again if needed and sends a new pass |

These follow 003's rules for size and padding. Night messages go only to the people in the chat, the two sides of a
request, and storytellers.

## Moving

1. The browser sends `goTo`. The session checks it, saves it and sends the new view.
2. LOTS opens the conversation if needed and sends a `voice` message with a pass.
3. The browser connects, then sends `arrived`, then leaves the old conversation.
4. LOTS allows what the person may send, and removes them from the old conversation if they are still there
   after 3 seconds.

## The browser's adapter

The only JavaScript. Rust calls it, and it reports events back.

| Call | Purpose |
|---|---|
| `devices`, `openMicrophone`, `openCamera` | Choosing and checking devices |
| `closeMicrophone`, `closeCamera`, `frame(person, element)` | Letting go of a device, and where each picture goes |
| `connect(place, conversation, url, pass)`, `leave(place)` | Enters a conversation and leaves the last one. There are two places: `here` and `aside` |
| `show(place, on)` | Sends the camera there |
| `speak(place, on)`, `hear(place, on)`, `gate(on, level)` | On this device only. LiveKit is not told |
| `volume(person, level)`, `allowSound`, `ring` | On this device only |
| `numbers(on)` | Connection statistics, once a second: each person's level in dB and bitrates of sound and pictures, and what this browser sends and receives. On this device only |

## The server's voice interface

`open`, `close`, `pass(person)`, `allow(person, sources)` and `remove(person)`, each for one conversation. Muting takes
the microphone out of what someone may send. `traffic` says how many bytes the voice server has received and sent;
LiveKit counts them on port 6789, next to its API. `GET /api/admin/voice-traffic` gives them to admins only, since
players could tell from them when others talk somewhere, such as at night.
LiveKit is one implementation, and the recorder used by tests is the other. No other module knows LiveKit.

## Settings

| Setting | Purpose |
|---|---|
| `LOTS_LIVEKIT_URL` | LiveKit's address for browsers. `wss://` outside development |
| `LOTS_LIVEKIT_API` | Its address for LOTS, on the private network |
| `LOTS_LIVEKIT_KEY`, `LOTS_LIVEKIT_SECRET` | Shared with LiveKit |

With all of them empty, LOTS runs without voice and shows none of it. With only some, it refuses to start.

LiveKit needs `auto_create: false`, `enable_remote_unmute: false` and `token_revocation` on, and `prometheus_port: 6789`
for its traffic. LOTS comes with a
configuration that has them.
