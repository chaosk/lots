# Contract: Rules Pack, Format 1

A JSON object describing a game. See the [schema](rules-pack.schema.json) and a short
[example](rules-pack.example.json).

| Field | Required | Meaning |
|---|---|---|
| `format` | yes | Always `lots-rules-pack` |
| `formatVersion` | yes | Always `1` for this version |
| `name` | yes | Shown to the storyteller |
| `author`, `version` | no | Shown to the storyteller |
| `teams` | yes | See below |
| `setup` | no | Player count to characters per team |
| `sizes` | no | Named ranges of player counts |
| `votes` | no | Vote requirements |
| `nightSteps` | no | Night steps that are not characters |
| `deathReminders` | no | Reminder labels offered after marking a death, such as `["Lost"]` |
| `characters` | no | Character library, written as in a [script](script.md) |

## Teams

`id`, `name`, `color` (`#rrggbb`) and `kind`:

- `player`: ordinary players. Also needs `side`: `good` or `evil`. With the optional `"seesBluffs":
  true`, its players get a place to note bluffs on their own screens
  ([003](../../003-remote-sessions/spec.md)).
- `traveller`: can join or leave at any time. Has no side.
- `mutator`: changes the rules and belongs to no player. Has no side.

There can be several teams of each kind.

## Setup and sizes

- `setup` maps a player count to characters per team, such as `"5": { "crew": 4, "wrecker": 1 }`. Only
  `player` teams may appear, and the numbers must add up to the count.
- `sizes` entries have `name`, `min`, `max` and `bluffs`. Ranges must not overlap.
- Travellers do not count towards the player count in either.

## Votes

`execution` and `exile` each have:

- `share`: a fraction written as two whole numbers, so `[1, 2]` means half
- `of`: `living` or `everyone`

If left out, execution is half of the living and exile is half of everyone. The total must be at
least the share.

## Night steps

`id`, `name`, optional `reminder`, and optional numbers `firstNight` and `otherNight`. Steps and
characters share one order. An ID cannot be both a step and a character.

## Pair rules

A character's `jinxes` hold rules for that character together with another one. They are written and used as in a
[script](script.md#pair-rules).

## Validation

All problems are reported together, each with a path such as `teams[2].color`. A pack is refused
for:

- an unknown `format` or `formatVersion`
- duplicate IDs, or a character whose team is not defined
- setup numbers that do not add up, or overlapping sizes
- a file over 2 MB, or text longer than the schema allows

Unknown fields are allowed, kept and reported as unsupported.
