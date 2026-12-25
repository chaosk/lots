# Contract: trait entries in scripts and packs

Entries go in a character's `special` list, as in the public script format. `type` and `name` choose the trait. The other fields are its options.

| `type` / `name` | Options | Checked on import |
|---|---|---|
| `selection` / `bag-disabled`, `bag-duplicate`, `good-duplicate`, `evil-duplicate` | | as in 002 |
| `selection` / `characters-unknown` | | |
| `ability` / `distribute-roles` | `time` | `time` |
| `ability` / `gives-bluffs` | | as in 004 |
| `reveal` / `replace-character` | | as in 004 |
| `signal` / `grimoire` | `time` | as in 004 |
| `vote` / `hidden` | | |
| `vote` / `multiplier` | `value`: integer | `value` is present and a whole number |
| `vote` / `extra-hands` | `value`: 1 to 9 | `value` in range |
| `vote` / `dead-only` | | |
| `ability` / `ghost-votes` | `time` | `time` |
| `ability` / `pointing` | `time`, `global`: character type id | `time`; `global` is a character type of the pack |
| `reminder` / `public` | | |
| `reminder` / `replace-type` | `value`: character type id | `value` is a character type of the pack |
| `reminder` / `takes-turn` | `value`, `when`: token texts | both are reminder token texts of the same character |

`time` is `pregame`, `day` or `night`. Without it, the action is offered at any time.

A pack may have, next to `characters`:

```json
"noAbility": ["Weakened", "Confused"]
```

These are reminder token texts, of any character. (The words here are only an example.)

## Problems

A problem with an entry never rejects the script. Instead the import report lists, once for each kind of problem:

- `Not supported yet: <type>/<name>` for unknown entries, as today. `open-eyes` is one of them.
- `<character>: <type>/<name> has an unknown time "<value>"`. The action is never offered.
- `<character>: <type>/<name> names a character type the pack doesn't have: "<value>"`. The trait does nothing.
- `<character>: <type>/<name> needs a value`, or `... has a value out of range`. The trait does nothing.
- `<character>: takes-turn names a token it doesn't have: "<text>"`. The trait does nothing.

## LOTS's own entries

`selection` / `characters-unknown` is not in the public format. While a mutator with it is in play, characters sent out reach players with no character and no side. Each player's own token shows the mutator for a moment as it arrives, and then goes blank. The storyteller still sees every character.
