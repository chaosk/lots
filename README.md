# LOTS

**Legally-distinct Open-source Town Square**: a web app for playing social deduction games
online, with hidden roles, a storyteller, nights and days, nominations and votes, around a shared
circle of seats. Voice, video and text are in the same page, and players install nothing.

[Features](#what-it-does) · [Bring your own game](#bring-your-own-game) ·
[Run your own server](#running-your-own-server) · [Development](#development) ·
[Releases](https://github.com/chaosk/lots/releases)

![A vote on the storyteller's board: Bo has nominated Fen, a countdown runs, and the hand goes round the circle counting the raised hands](docs/pictures/vote.gif)

## What it does

### A board for the storyteller

Seats, characters, reminder tokens, the night order, deaths, nominations, votes and the final
reveal. Several storytellers can run a game together, and there are timers and keyboard shortcuts.

![The storyteller's board at night, with every character, two reminder tokens and the order of the first night](docs/pictures/night.webp)

### Nights without whispering

The storyteller wakes a player with a message built from blocks, and the player answers the same
way. Both can look back at everything that was said. Packs can bring ready-made messages for
their characters.

![Writing a night message to Bo, with answers, numbers and ready-made messages to choose from](docs/pictures/night-message.webp)

### Each player sees only what they may

<img align="right" width="260" src="docs/pictures/phone.webp" alt="The same game on Hal's phone, showing only Hal's own character">

This is the same game on Hal's phone. Hal knows only their own character, and the others' never
reach their browser.

Players join by link, on a computer or a phone, and sign in with Discord or email, or play as
a guest with only a nickname; each server chooses which of these it offers. They keep their own
notes on the board: who they think is who, and what they were told. Spectators can watch.

### Talking

- **Voice and video** in the main circle, with places to split off to, private chats, night chats
  with the storyteller, and a call back to the circle.
- **Text chat**, private only between neighbouring seats. Everyone sees an envelope pass, but not
  what it says.

### Votes your way

Live votes with a moving hand, and traits that packs and scripts can switch on: secret or
weighted votes, votes that point at a player, and characters that are sent out later or kept from
players.

<br clear="right">

What each feature does is specified in [`specs`](specs), and [`docs/roadmap.md`](docs/roadmap.md)
lists them in order.

## Bring your own game

LOTS knows how such games are run, not what is in them. Character types, setup numbers, characters and
their abilities come from two JSON files that the storyteller loads:

- a **rules pack**, for the game: its character types, setup numbers, night steps, vote rules, words and
  character library;
- a **script**, for one game's characters, chosen from the pack or written out in full.

LOTS ships only a small original example of each, in [`content/example`](content/example), which
is the game in the pictures above. It holds no other publisher's characters, text or art. Pictures
in a pack are links, which the players' browsers load from wherever they point.

## Principles

The project's rules are in [`.specify/memory/constitution.md`](.specify/memory/constitution.md).
In short:

- **No third-party content.** Nothing in this repository may come from another publisher, tests
  and fixtures included.
- **Hidden information stays hidden.** Each person's browser receives only what they may know,
  and tests check this for every kind of viewer.
- **The storyteller decides.** LOTS counts and shows; it doesn't rule.
- **Games are data.** New rules come from packs, not code.
- **Core rules are tested first**, in a library with no network, storage, clock or randomness.

## Running your own server

See [`SELF-HOSTING.md`](SELF-HOSTING.md). You need Docker, a domain, and email, Discord or guests
for people to get in. Voice is optional.

## Development

You need Rust (the version is pinned in [`rust-toolchain.toml`](rust-toolchain.toml)),
[`cargo-leptos`](https://github.com/leptos-rs/cargo-leptos), Docker and Node.js.

```bash
./scripts/dev     # starts the database and voice server, then LOTS on port 4000, rebuilding on save
./scripts/check   # formatting, lints, Rust tests, the build, and the browser tests
```

`./scripts/dev` copies `.env.example` to `.env` the first time. Browser tests take arguments as
Playwright does, such as `./scripts/check tests/voting.spec.ts --project=desktop`.

`./scripts/readme-pictures` takes the pictures above again, after the pages change. It also needs
ImageMagick and ffmpeg.

| Folder | What is in it |
|---|---|
| `core` | The game rules: commands, what each person may see, packs and scripts |
| `types` | What the server and the browser share |
| `src`, `server` | The server: accounts, sessions, storage, email, Discord and voice |
| `app`, `frontend` | The pages, with Leptos, rendered on the server and run in the browser |
| `voice` | The browser side of voice and video |
| `migrations` | The database |
| `tests` | Server tests, with a database |
| `e2e` | Browser tests, with Playwright |
| `content/example` | The original example rules pack and script |
| `specs`, `docs` | What each feature does, and why |

## Continuous integration and releases

Every push runs the Rust tests, the lints, a check of the dependencies with `cargo deny` (see
[`deny.toml`](deny.toml)) and the browser tests on GitHub Actions. It also builds a
static Linux program and pushes an image to `ghcr.io/chaosk/lots`, tagged with the commit.

To release, raise the version in the root `Cargo.toml` in a pull request labelled `release`.
Merging it tags that version. The tag's run publishes the image as that version and as `latest`,
and makes a GitHub release with the program and its site attached. The release notes are the
merge commit's description.

## License

MIT. See [`LICENSE`](LICENSE).
