# Data model: Traits

## Trait (content, read from the script)

| Variant | Entry | Options |
|---|---|---|
| `ChoosesAssignments` | `distribute-roles` | `time` |
| `NeverDealt` | `bag-disabled` | |
| `Repeats` | `bag-duplicate` | |
| `LetsRepeat(Side)` | `good-duplicate`, `evil-duplicate` | |
| `CharactersUnknown` | `selection` / `characters-unknown` (LOTS's own entry) | |
| `ReplacesCharacter` | `reveal` / `replace-character` | |
| `SeesBoard` | `signal` / `grimoire` | `time` |
| `GivesBluffs` | `gives-bluffs` | |
| `SecretVotes` | `vote` / `hidden` | |
| `Multiplier(i32)` | `vote` / `multiplier` | `value`: whole number, may be negative or zero |
| `ExtraHands(u8)` | `vote` / `extra-hands` | `value`: 1 to 9 |
| `DeadOnly` | `vote` / `dead-only` | |
| `FinalVotesBack` | `ability` / `ghost-votes` | `time` |
| `Pointing { character_type }` | `ability` / `pointing` | `time`, `global`: a character type of the pack, or none |
| `PublicReminders` | `reminder` / `public` | |
| `ReplaceType(character_type)` | `reminder` / `replace-type` | `value`: a character type of the pack |
| `TakesTurn { token, when }` | `reminder` / `takes-turn` | `value` and `when`: texts of the character's reminder tokens |

Each also keeps `time: Option<Time>` where the entry has one. Unknown entries, `open-eyes` included, stay in `unsupported` as today.

## Content (changed)

| Field | Meaning |
|---|---|
| `no_ability: Vec<String>` | New. From the pack's `noAbility`: reminder token texts that take an ability away |

## Nomination (game, saved; new fields default to empty)

| Field | Meaning |
|---|---|
| `secret: bool` | Set before the vote starts. Players and spectators without board access never receive its voters or count |
| `weights: BTreeMap<Uuid, i32>` | Fixed per seat when the pointer passes: hands × multipliers. Missing means 1 |
| `free: Vec<Uuid>` | Seats whose final vote isn't spent: extra hands with the storyteller's token, or a dead-only vote |
| `only_dead: bool` | Set at the start of an execution vote while a dead-only character has its ability |
| `hands: BTreeMap<Uuid, u8>` | Extra hands raised, for those allowed |

`aim` gains `None`: no majority is needed.

## PointingVote (game, saved)

| Field | Meaning |
|---|---|
| `id` | |
| `character` | Whose trait started it |
| `taking_part: Vec<Uuid>` | Seats, fixed at the start from counted-as character types, or every player |
| `arrows: BTreeMap<Uuid, Uuid>` | From seat to seat. Missing means not pointing |
| `frozen_at: Option<i64>` | When the countdown ends. After it, arrows can't change |

A seat that leaves takes its arrow and the arrows at it.

## PublicSeat (view, changed)

| Field | Meaning |
|---|---|
| `reminders: Vec<Reminder>` | Only tokens of characters with public reminders |

## Viewer rules

| What | Storytellers, board access | Players taking part | Other players, spectators |
|---|---|---|---|
| Secret vote: voters, count, sounds | Yes | Own hand only, "?" | Nothing but that it's secret, and the majority |
| Pointing vote | Yes | Every arrow | Nothing |
| Public reminder tokens | Yes | Yes | Yes |
| Other reminder tokens | Yes | No | No |
| Extra night steps | Yes | No | No |
