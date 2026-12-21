# LOTS

**Legally-distinct Open-source Town Square**: a web app for playing social deduction games with
hidden roles, a storyteller, nights and days, nominations and votes, around a shared circle of
seats. It is built for remote play first, with voice, video and text in the same page.

LOTS knows how such games are run, not what is in them. Teams, setup numbers, characters and
their abilities come from two JSON files that the storyteller loads:

- a **rules pack**, for the game: its teams, setup numbers, night steps, vote rules, words and
  character library;
- a **script**, for one game's characters, chosen from the pack or written out in full.

LOTS ships only a small original example of each, in [`content/example`](content/example). It
holds no other publisher's characters, text or art. Pictures in a pack are links, which the
players' browsers load from wherever they point.

## What it does

- Accounts with Discord or email sign-in, and guests who only give a nickname. Each server chooses
  which of them it offers.
- A storyteller board: seats, characters, reminder tokens, night order, deaths, nominations, votes
  and the final reveal.
- Sessions joined by link, where players keep their own notes and the storyteller sees
  everything.
- Live votes with a moving hand, timers, several storytellers and spectators.
- Night messages built from blocks, with replies and history.
- Voice and video: the main circle, places to split off to, private chats, night chats and a
  call-back.
- Text chat, private only between neighbouring seats, with a public envelope that shows a message
  passing but not what it says.
- Traits that packs and scripts can switch on, such as secret or weighted votes, votes that point
  at a player, and characters that are sent out later or kept from players.

What each feature does is specified in [`specs`](specs), and [`docs/roadmap.md`](docs/roadmap.md)
lists them in order.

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
