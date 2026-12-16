# Contract: Script

A JSON array in the [publicly documented format](https://github.com/ThePandemoniumInstitute/botc-release#homebrew-scripts).
It is read together with a [rules pack](rules-pack.md).

## Entries

| Entry | Meaning |
|---|---|
| `"lampkeeper"` or `{ "id": "lampkeeper" }` | A role defined in the rules pack |
| Object with `id`, `name`, `team` and `ability` | A complete role, used instead of any pack role with that ID |
| Object with `"id": "_meta"` | Information about the script. At most one |

An object with some, but not all, of the four role fields is an error.

## Supported fields

- **Role**: `image`, `firstNight`, `firstNightReminder`, `otherNight`, `otherNightReminder`,
  `reminders`, `remindersGlobal`, `special`
- **Information**: `name`, `author`, `firstNight`, `otherNight`, `bootlegger` (extra rules, shown
  to the storyteller)

Text limits match the rules pack schema and are at least as generous as the documented ones.

## Night order

1. If the script's information has a `firstNight` or `otherNight` list, that list sets the order.
2. Otherwise roles and pack night steps are sorted by their numbers. Zero or missing means no
   step. Equal numbers keep file order, with pack steps first.
3. IDs in a list that match no role or night step are skipped and reported.
4. The board shows pack steps, and steps for roles in play.

## Special features

`distribute-roles` on a mutator allows chosen assignments. Every other `special` entry is kept
and reported as not supported yet.

## Refused

Files over 512 KB, unknown role IDs, duplicate IDs, teams the pack does not define, and incomplete
roles. All problems are reported together.
