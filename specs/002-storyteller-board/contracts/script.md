# Contract: Script

A JSON array in the [publicly documented format](https://github.com/ThePandemoniumInstitute/botc-release#homebrew-scripts).
It is read together with a [rules pack](rules-pack.md).

## Entries

| Entry | Meaning |
|---|---|
| `"lampkeeper"` or `{ "id": "lampkeeper" }` | A character defined in the rules pack |
| Object with `id`, `name`, `team` and `ability` | A complete character, used instead of any pack character with that ID. `team` is one of the pack's character types |
| Object with `"id": "_meta"` | Information about the script. At most one |

An object with some, but not all, of the four character fields is an error.

## Supported fields

- **Character**: `image`, `firstNight`, `firstNightReminder`, `otherNight`, `otherNightReminder`,
  `reminders`, `remindersGlobal`, `setup`, `special`, `jinxes`, and our own `messages`
  ([night messages](rules-pack.md#night-messages))
- **Information**: `name`, `author`, `firstNight`, `otherNight`, `bootlegger` (extra rules, shown
  to the storyteller)

`image` is an `https://` link, or a list of up to three of them.

Text limits match the rules pack schema and are at least as generous as the documented ones.

## Night order

1. If the script's information has a `firstNight` or `otherNight` list, that list sets the order.
2. Otherwise characters and pack night steps are sorted by their numbers. Zero or missing means no
   step. Equal numbers keep file order, with pack steps first.
3. IDs in a list that match no character or night step are skipped and reported.
4. The board shows pack steps, and steps for characters in play.

## Special features

| Entry | Effect |
|---|---|
| `distribute-roles`, on a mutator | Allows chosen assignments. Assigning only puts characters on the board, and the storyteller sends them out ([feature 007](../../007-traits/spec.md)) |
| `bag-disabled` | The character is never assigned. The storyteller gives it to a player once the first night has begun |
| `replace-character`, of type `reveal` | Whoever has the character's first `remindersGlobal` token really is this character. The final reveal shows them as it. A token that is upside down doesn't count |
| `grimoire`, of type `signal` | The storyteller can send whoever has the character a copy of the board at night ([feature 004](../../004-night-communication/spec.md), FR-019) |
| `bag-duplicate` | Several players can have the character |
| `good-duplicate`, `evil-duplicate` | While the character is chosen, or the mutator is in play, several players can have the same good or evil character |
| `gives-bluffs` (LOTS's own) | While the character is in play, as a mutator or dealt to someone, the storyteller has bluffs at any number of players: as many as the pack's size with the most. Everyone else learns of it only from a mutator, because who was dealt what is secret |

Since [feature 007](../../007-traits/spec.md), these are supported too. Their options and import checks are in
[its contract](../../007-traits/contracts/script.md).

| Entry | Effect |
|---|---|
| `vote` / `hidden` | The storyteller can make a vote secret: only they see the hands and the count |
| `vote` / `multiplier` | A seat with one of the character's tokens face up counts its vote `value` times |
| `vote` / `extra-hands` | A dead player who notes one of its tokens on their own seat may raise up to `value` hands |
| `vote` / `dead-only` | While its living holder has their ability, only the dead vote in executions, without spending their final vote |
| `ability` / `ghost-votes` | The storyteller can give every dead player their final vote back |
| `ability` / `pointing` | The storyteller can start a pointing vote, for everyone or for the character type in `global` |
| `reminder` / `public` | Everyone sees the character's tokens on the seats |
| `reminder` / `replace-type` | A seat with one of its tokens counts as the character type in `value`, in lists of a character type's players |
| `reminder` / `takes-turn` | A seat with its `value` token makes the character wake at that seat's character's step |
| `selection` / `characters-unknown` (LOTS's own) | While the mutator is in play, players are sent no character and no side |

A pack may also list `noAbility`: reminder token texts that take a character's ability away, as far as traits go.

`setup: true` marks a character that changes the setup. The board points it out, and leaves the numbers to the
storyteller. Every other `special` entry, `open-eyes` among them, is kept
and reported as not supported yet.

## Pair rules

A character's `jinxes` field is a list of rules for that character together with another one, such as
`[{ "id": "cook", "reason": "The rule." }]`. LOTS calls them pair rules.

1. One of the two characters is enough. It doesn't matter which has the entry.
2. A rule counts only if both characters are on the script. Others are left out without a message,
   because packs have rules for many more pairs than one script needs.
3. If the script has a rule for two characters, the pack's rules for the same two are not used. Otherwise the
   pack's are used, also for a character that the script defines itself.
4. The rules are shown to the storyteller and change nothing by themselves.

A character can have up to 100 entries. A rule between a character and itself is an error.

## Refused

Files over 512 KB, unknown character IDs, duplicate IDs, character types the pack does not define, and incomplete
characters. All problems are reported together.
