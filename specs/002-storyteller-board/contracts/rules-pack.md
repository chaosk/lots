# Contract: Rules Pack, Format 1

A JSON object describing a game. See the [schema](rules-pack.schema.json) and a short
[example](rules-pack.example.json).

| Field | Required | Meaning |
|---|---|---|
| `format` | yes | Always `lots-rules-pack` |
| `formatVersion` | yes | Always `2` for this version. Version 1 called character types `teams`, and each character's `team` |
| `name` | yes | Shown to the storyteller |
| `author`, `version` | no | Shown to the storyteller |
| `characterTypes` | yes | See below |
| `setup` | no | Player count to characters per character type |
| `sizes` | no | Named ranges of player counts |
| `votes` | no | What nominations and votes need, and what they cost |
| `sides` | no | What the two sides are called |
| `terms` | no | What some parts of the board are called. See [below](#terms) |
| `nightSteps` | no | Night steps that are not characters |
| `deathReminders` | no | Reminder labels offered after marking a death, such as `["Lost"]` |
| `reminders` | no | Reminder tokens of no character, offered for any seat whatever is in play. Up to 20, each a text of 1-60 characters, or an object with that `text`, an optional `image` (one link that starts with `https://`) and an optional `side` (`"good"` or `"evil"`, which colours the token), such as `["Lost", { "text": "Good", "side": "good" }]`. Each text once. Nobody can change their words |
| `locations` | no | Where people can go to talk by day, such as `["The mill", "The harbour"]`. At most 12, each 1-40 characters and different. A session starts with these, and with another pack it takes that pack's. Nobody changes them during a session |
| `footnote` | no | One line under the list of characters, up to 200 characters, that says what a mark in their text means, such as `"* Not the first night"` |
| `messages` | no | Night messages to start from. See [below](#night-messages) |
| `characters` | no | Character library, written as in a [script](script.md), except that a character's type is `characterType`, where a script has `team`. The same goes for `players` in its messages |
| `idsIgnoreUnderscores` | no | `true` or `false` (the default). When `true`, underscores in character and night step IDs don't count, here and in every script used with this pack: `tea_cup` and `teacup` are the same character. They are taken out of each ID, its pair rules, night orders and the characters messages name, before anything else is read, so two IDs that differ only by underscores are the same ID twice |

## Character types

`id`, `name`, `color` (`#rrggbb`) and `kind`:

- `player`: ordinary players. Also needs `side`: `good` or `evil`. With the optional `"seesBluffs":
  true`, its players get a place to note bluffs on their own screens
  ([003](../../003-remote-sessions/spec.md)).
- `traveller`: can join or leave at any time. Has no side.
- `mutator`: changes the rules and belongs to no player. Has no side.

There can be several character types of each kind.

With the optional `"listed"`, `true` or `false`, a character type's characters are on the
Characters sheet that everyone can open, or not. Without it, travellers aren't and every other
kind is.

## Setup and sizes

- `setup` maps a player count to characters per character type, such as `"5": { "crew": 4, "wrecker": 1 }`. Only
  `player` character types may appear, and the numbers must add up to the count.
- `sizes` entries have `name`, `min`, `max` and `bluffs`. Ranges must not overlap.
- Travellers do not count towards the player count in either.

## Votes

`execution` and `exile` each have:

- `share`: a fraction written as two whole numbers, so `[1, 2]` means half
- `of`: `living` or `everyone`

If left out, execution is half of the living and exile is half of everyone. The total must be at
least the share.

The rest of `votes` is about executions only. Everyone can vote on an exile, as often as there is one.

| Field | Values | If left out |
|---|---|---|
| `dead` | How often a dead player votes: `once`, `never` or `always` | `once`, their final vote |
| `ties` | Who is to be executed when two have the day's most votes: `nobody`, or the `first` or `last` of them | `nobody` |
| `nominations` | `made` and `received`: how many a player can make and receive in a day, from 1 to 20, or `null` for any number | 1 of each |

- `ties` decides the number shown for a later vote: `nobody` shows how many tie and how many execute, `first` how many
  it takes to beat the highest, and `last` how many it takes to equal it. As always, the storyteller decides what
  follows.
- `nominations` only decides when the storyteller is asked first. They can always go on.

```json
"votes": { "dead": "never", "ties": "first", "nominations": { "made": 2, "received": null } }
```

## Sides

`sides` has a name of up to 30 characters for `good`, `evil` or both, such as `{ "good": "Crew", "evil": "Wreckers" }`.
They are shown wherever LOTS names a side. Everything else in the file keeps calling them `good` and `evil`, and so do
scripts. If left out, they are Good and Evil. They can't both have the same name.

## Terms

`terms` renames parts of the board for the pack's players, each up to 30 characters:

| Field | LOTS calls it | Where |
|---|---|---|
| `circle` | Circle | The seats with their tokens, its heading and the storyteller's tab for arranging it |
| `mutators` | Mutators | Characters that belong to nobody, their tab, tray and heading |

Such as `{ "circle": "Table", "mutators": "Weather" }`. Within a sentence, a name is written in lower case unless it
has capitals after its first letter, such as `NPCs`. Any other field is a problem.

## Night steps

`id`, `name`, optional `reminder`, and optional numbers `firstNight` and `otherNight`. Steps and
characters share one order. An ID cannot be both a step and a character.

## Pair rules

A character's `jinxes` hold rules for that character together with another one. They are written and used as in a
[script](script.md#pair-rules).

## Night messages

`messages` is a list of presets with `id`, `name`, `blocks` and, if you like, a `color` and a `picture`. A character
can have its own list. A pack without any gets general ones. Each block has one
field, such as `{ "text": "Pick a player" }` or `{ "characters": "bluffs" }`, and `null` leaves a gap for the
storyteller. All of them are in
[feature 004](../../004-night-communication/contracts/messages.md#presets-in-a-rules-pack-or-character).

## Validation

All problems are reported together, each with a path such as `characterTypes[2].color`. A pack is refused
for:

- an unknown `format` or `formatVersion`
- duplicate IDs, or a character whose character type is not defined
- setup numbers that do not add up, or overlapping sizes
- a file over 2 MB, or text longer than the schema allows

Unknown fields are allowed, kept and reported as unsupported.
