# Contract: Voice and Video

Extends [sessions](../../003-remote-sessions/contracts/sessions.md). Views gain the fields in
[data-model.md](../data-model.md).

## Commands

| Who | Command | Contents |
|---|---|---|
| Anyone in the session | `goTo` | A conversation: the main circle, a location, or, for storytellers and spectators, a chat |
| Player, storyteller | `invite` | Account ID. By day |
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
{ "type": "voice", "here": { "conversation": "…", "url": "wss://…", "pass": "…" }, "aside": null, "may": ["microphone", "camera"] }
```

`aside` is the night chat. A message arrives whenever any of this changes. `null` for `here` means that voice is not
available now.

| Message | Who | Purpose |
|---|---|---|
| `callBack` | everyone in the session | The signal to come back, with a sound |
| `requestEnded` | the sender of a request | `no_answer`, `declined` or `ended` |

**Browser to server**

| Message | Purpose |
|---|---|
| `voiceHere` | This page takes the person's sound. Sent when they first use voice on it |
| `arrived` | It is connected to this conversation. LOTS then allows sending |
| `voiceLost` | LiveKit let go. LOTS opens the conversation again if needed and sends a new pass |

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
| `connect(url, pass)` | Enters a conversation |
| `send(output)`, `show(camera)`, `leave()` | In that conversation |
| `sound(output, on)`, `gate(output, on)` | On this device only. LiveKit is not told |
| `volume(person, level)` | On this device only |

## The server's voice interface

`open`, `close`, `pass`, `allow(person, sources)`, `remove(person)` and `mute(person)`, each for one conversation.
LiveKit is one implementation, and the recorder used by tests is the other. No other module knows LiveKit.

## Settings

| Setting | Purpose |
|---|---|
| `LOTS_VOICE_URL` | LiveKit's address for browsers. `wss://` outside development |
| `LOTS_VOICE_API` | Its address for LOTS, on the private network |
| `LOTS_VOICE_KEY`, `LOTS_VOICE_SECRET` | Shared with LiveKit |

With all of them empty, LOTS runs without voice and shows none of it. With only some, it refuses to start.

LiveKit needs `auto_create: false`, `enable_remote_unmute: false` and `token_revocation` on. LOTS comes with a
configuration that has them.
