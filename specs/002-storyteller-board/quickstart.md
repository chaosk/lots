# Quickstart: Checking the Storyteller Board

These commands describe the finished feature. Nothing is built yet.

## Prerequisites

Rust 1.100 with `wasm32-unknown-unknown`, Trunk, Docker, and Node for the browser tests.

```bash
rustup target add wasm32-unknown-unknown
docker compose up -d db
```

## Automated checks

```bash
cargo test --workspace
(cd crates/lots-web && trunk build --release)
(cd e2e && npm ci && npx playwright test)
```

## Run it

```bash
(cd crates/lots-web && trunk build)
cargo run -p lots-server
```

Open the address it prints.

## Rehearsal

Use the files in `content/example/`.

1. **Import** the example pack, then the script. Roles show the right teams and colours.
2. **Import a broken script** with an unknown ID, a duplicate and an undefined team. All three
   problems are listed and nothing is saved.
3. **Seat eight players.** Turn on circle editing, swap two and move another. Turn it off and
   confirm that dragging does nothing.
4. **Choose roles** with the wrong number. Dealing is refused with a reason. Fix it and deal.
5. **Add the mutator** that allows chosen assignments, assign two roles and deal again. Those two
   stay, and the rest are random.
6. **Run the first night.** The order matches the files. Add a role marker and a custom one.
7. **Run a day** with votes of 4, 4 and 5 among eight living players. The hints are: on the
   block, tie, on the block. The block changes only when you change it.
8. **Seat a traveller** and nominate them. The history marks it as an exile and no final vote is
   spent.
9. **Mark two deaths at night** and remove one. Start the day: nothing is announced until you
   select the other. Mark a death by day: it shows at once.
10. **Go back** to the previous phase within 30 seconds. After 30 seconds, the option is gone.
11. **Stop the server during an open vote**, restart it and reload. Nothing confirmed is lost.
12. **Start the reveal**, cancel it, start again and finish. Every role and the winning side are shown.
13. **Open a game's address from another account.** It says the game was not found.

Expected behaviour is defined in [spec.md](spec.md) and [data-model.md](data-model.md).
