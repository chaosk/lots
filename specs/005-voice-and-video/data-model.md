# Data Model: Voice and Video

Extends the [session](../003-remote-sessions/data-model.md). IDs are random. Everything here is saved in the session's
state, except where noted. No sound or picture is ever saved.

## Conversation

| Field | Notes |
|---|---|
| id | |
| kind | Main circle, location, chat by day, or night chat |
| voice room | The random name of its LiveKit room. Sent only to people entering it |
| people | Players and storytellers in it |
| listeners | Spectators in it, by day. Others see only whether there are any |

- There is always one main circle.
- By day, everyone is in exactly one conversation.
- At night, everyone is in the main circle. A night chat is extra: one player, and one or more storytellers.
- A chat disappears when its last player or storyteller leaves. Remaining listeners go to the main circle.

## Location

`id`, name (1-40 characters) and place in the list. At most 12. A session starts with the `locations` of its rules
pack, and takes another pack's when its files change; whoever was in one goes back to the circle. Storytellers' changes
stay when the next game starts with the same files.

## Request

| Field | Notes |
|---|---|
| id | |
| kind | Invitation to a chat, asking to be let in, or night chat |
| from | Account ID |
| to | An account, a chat, or all storytellers |
| expires at | 30 seconds after it was sent |

- One open request per person. A new one replaces it.
- An invitation by someone already in a chat is to that chat.
- Two people who invite each other are brought together at once.
- All requests by day end when night begins or a nomination starts. All night requests end when day begins.

## Following

Account ID to the seat's account ID. For spectators and storytellers only. Ends when the follower goes
somewhere else, or when the followed player leaves their seat or the session.

## Person additions

| Field | Where | Notes |
|---|---|---|
| muted by a storyteller | state | Until the person turns the microphone on |
| voice connection | memory | Which of their open pages has the sound: the one used last |
| arrived | memory | Whether LiveKit may be told to let them speak |

Whether a camera is on, and what a microphone sends, is known to LiveKit and the people in the conversation. Devices, volumes
and the gate's level are kept in the browser only.

## Moving

```text
by day:    main circle <-> location <-> chat        one at a time
nomination or night begins -> everyone in the main circle
nomination open            -> nobody may leave it
night:     main circle, and for two or more people also a night chat
day begins -> night chats end first, then the day is announced
```

## What each person may send

| | Main circle by day | Main circle at night | Location or chat | Night chat |
|---|---|---|---|---|
| Storyteller | Sound and camera | Sound | Sound and camera | Sound and camera |
| Player | Sound and camera | Sound | Sound and camera | Sound and camera, if in it |
| Spectator | Nothing | Nothing | Nothing | Not let in |

## Views

| View | Addition |
|---|---|
| Public | Main circle, locations and chats by day, each with its people and whether anyone listens; who is muted by a storyteller |
| Every person | Where they are, and their own requests |
| Player | Their own night chat and night requests |
| Board | All night chats and night requests |
| Board, read only | Nothing about night chats or night requests |

**Rules checked by tests**

- Two sessions that differ only in night chats and night requests give everyone else the same view, and LiveKit the
  same orders for the main circle.
- Each action, tried by each part by day, at night and during a nomination, does what "Who can do what" in the
  spec says.
- Nobody is ever in two conversations by day, or in none.
- No order ever allows a spectator to send, or a camera in the main circle at night.
- After any command, the passes and permissions given match where everyone is.
