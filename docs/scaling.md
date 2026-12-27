# Scaling

How many games one LOTS server holds, how to measure it, and what running more than one server
still needs.

## Target

50 games at once on one machine with 4 processors and 8 GB of memory, with LOTS and Postgres on
it and voice and video on LiveKit machines of their own. Each game has 12 players, a storyteller
and 5 spectators, so 50 games are 900 live connections. Tested at 100 games for bursts.

At 50 games, and still at 100:

- a move is answered within 200 ms at the 99th percentile, and within 500 ms during a vote
- nobody is let go of for falling behind on a good connection
- no move goes unanswered

Voice and video are not part of this. One game of 15 with cameras sends about 40 to 60 Mbit/s,
so 50 such games need several LiveKit machines. Voice alone is about 7 Mbit/s a game.

## Measuring

`tests/load.rs` plays many games at once against a server started by the test. Each game is set
up, then all of them play together for some days: at night the storyteller places reminders,
sends messages and marks a death; by day they nominate twice, players raise hands as the pointer
goes round, and everyone says something in the chat. Spectators only watch.

```sh
docker compose up -d
cargo test --release --test load -- --ignored --nocapture
```

Its settings, all from the environment:

| Setting | Default | |
|---|---|---|
| `LOTS_LOAD_GAMES` | 50 | Games at once |
| `LOTS_LOAD_PLAYERS` | 12 | Players in each, 5 to 12, which the example pack allows |
| `LOTS_LOAD_SPECTATORS` | 5 | Spectators in each |
| `LOTS_LOAD_DAYS` | 3 | Days each game lasts |
| `LOTS_LOAD_PACE_MS` | 2000 | The longest anyone waits before their next move |
| `LOTS_LOAD_CONNECTIONS` | 10 | The server's database connections |
| `LOTS_LOAD_THREADS` | 4 | The server's threads, one for each processor of the machine it stands for |
| `LOTS_LOAD_URL` | | A server running on its own, instead of one in the test |
| `LOTS_LOAD_PID` | | That server's process, to report its processor and memory use |

It reports what the browsers saw (how long a move took to be answered, how long a change took to
reach a spectator, and anything refused, unanswered or closed), what the server measured itself
(the metrics in SELF-HOSTING.md, when it runs in the test), and how large the saved sessions
became. It fails if a move went unanswered or a connection closed.

The browsers run in the same process as the server and share its processors. To see what the
server alone uses, run one on its own and point the test at it:

```sh
docker compose exec db psql -U lots -d lots -c "CREATE DATABASE lots_load"
cargo build --release -p lots-server
TOKIO_WORKER_THREADS=4 LOTS_DATABASE_CONNECTIONS=10 \
  DATABASE_URL=postgres://lots:lots@127.0.0.1:5433/lots_load \
  LOTS_LISTEN=127.0.0.1:4190 LOTS_PUBLIC_URL=http://127.0.0.1:4190 LOTS_GUESTS=true \
  LEPTOS_OUTPUT_NAME=lots LEPTOS_SITE_ROOT=target/site target/release/lots &  # after cargo leptos build
LOTS_LOAD_URL=http://127.0.0.1:4190 LOTS_LOAD_PID=$! \
  DATABASE_URL=postgres://lots:lots@127.0.0.1:5433/lots_load \
  cargo test --release --test load -- --ignored --nocapture
```

`LOTS_LOAD_PID` makes it report the server's processor and memory use. Use a new database for
each run. Keep servers of your own off ports 4100 to 4140, which the browser tests use.

Between runs, wait a minute: every connection of a run holds a port for a while after it closes.
Runs on a desktop vary: three runs of 100 games in the same setting had 99th percentiles from 47
to 309 ms. Compare changes over several runs, taking turns.

## Results

On an Apple M1 Max (10 processors), with Postgres 17 in Docker on the same machine, 12 players and
5 spectators a game, 3 days, moves up to 2 seconds apart. The games last about 65 seconds.

With the server in the test's process:

| Games | Threads | Connections | Answer p50 / p99 / max | Change to a spectator, p99 | Commands a second | Saves a second | Waiting for a connection |
|---|---|---|---|---|---|---|---|
| 50 | 4 | 10 | 5 / 42 / 87 ms | 15 ms | 100 | 145 | in 2 of 602 looks |
| 100 | 2 | 10 | 7 / 92 / 292 ms | 10 ms | 194 | 280 | |
| 100 | 4 | 10 | 5 / 47 / 117 ms | 10 ms | 194 | 281 | in 15 of 623 looks, at most 42 |
| 200 | 4 | 10 | 53 / 1050 / 1626 ms | 11 ms | 368 | 505 | in 327 of 659 looks, at most 173 |
| 200 | 4 | 30 | 19 / 779 / 1202 ms | 25 ms | 379 | 534 | in 101 of 636 looks, at most 157 |

With the server on its own, 4 threads:

| Games | Connections | Answer p50 / p99 / max | Change to a spectator, p99 | Processor, mean / most | Memory, most |
|---|---|---|---|---|---|
| 100 | 10 | 9 / 249 / 484 ms | 13 ms | 59% / 119% of one | 396 MB |
| 200 | 10 | 241 / 2066 / 2758 ms | 15 ms | 89% / 131% of one | 1104 MB |
| 200 | 30 | 72 / 1772 / 2465 ms | 81 ms | 87% / 141% of one | 922 MB |

- The target holds: at 100 games, twice the target, a move is answered within 50 to 310 ms at the
  99th percentile, depending on the run, against 200 ms wanted at 50 games.
- Between 100 and 200 games, the database is the limit. Moves wait for a connection, and more
  connections help little, because each save then takes longer (8 ms on average with 10, 13 ms
  with 30). A command is mostly its save: about 4 of its 6 ms at 100 games.
- LOTS itself uses little of the machine: under one and a half processors at 200 games, and 200
  to 300 KB of memory for each live connection.
- Postgres is not short of processors either (under one of the ten Docker has), which points at
  the writing: every save writes the whole session again, 16 to 25 KB, 500 times a second at 200
  games, and Postgres keeps a value that large apart from its row, in pieces. This isn't measured
  yet.
- Changes reach spectators quickly however busy it is, because showing them needs no database.
- There are more saves than commands, because the pointer saves at each seat it passes.

## Doing more on one server

Nothing has to change for the target. Done anyway, since it makes answers quicker at any load:

- **Votes are written apart from the rest of a session** (format 6). Raised hands and steps of the
  pointer are most saves, and they change only the votes, so those saves write a few hundred bytes
  in one statement instead of the whole session in a transaction. At 10 games, alternating three
  runs each: a raised hand was answered in 5.5–8.5 ms at the median instead of 7.4–10.7 ms, saves
  took 3–7 ms instead of 5–9 ms on average, and they wrote 6.4 KB instead of 15.9 KB on average. At
  200 games with the server on its own, a trial of the same idea brought the median answer from
  176–207 ms to 67–117 ms, and p99 from 1.8–2.1 s to 1.5 s.

Tried, and measured to make no difference here:

- Saving with one `UPDATE` instead of a transaction when only the session's row changes, which
  saves two round trips: saves took as long, since the round trips are a small part of them.
- `synchronous_commit = off` and `commit_delay` for the server's connections: waiting for the disk
  is not what takes the time either.

What may help, to be measured on a Linux machine with its own Postgres before it is done:

1. Writing even less with each save: the rest of the session only where it changed, or kept small
   enough to stay in its row. Votes are apart already (above).
2. A Postgres of its own, with fast disks. Raise `LOTS_DATABASE_CONNECTIONS` only as far as it
   keeps up; past that, saves only get slower.
3. Fewer database looks while nothing happens. Each running session looks every 3 seconds
   (`CHECK_EVERY`), so 200 sessions make about 70 looks a second, on every server.

Leave alone what isn't measured to matter: making views (1 ms each) and the size of what is sent
(about 280 bytes a message).

## More than one server

Principle V asks that growth mean more servers, not a redesign. Most of that is in place:

- Every confirmed change is saved, so any server can open a session where another left it
  (`tests/restart.rs`, `tests/many_servers.rs`).
- Sign-outs, new names and pictures, chat, and changes to a session made beside it reach every
  server through Postgres `LISTEN` and `NOTIFY` (`src/sessions/notices.rs`).
- Limits on requests are counted in the database, so servers share them.
- Countdowns and the daily cleanup work with any number of servers (`held_until`, `sweep`).
- A save that another server got to first is refused, and everyone in that session connects again
  and reads what the database has. `lots.sessions.overtaken` counts these.

What is missing is that each session runs on **one** server at a time. Two servers that both run a
session take turns overtaking each other, and everyone on the slower one connects again at each
turn. It stays correct, but people notice.

Which server runs a session is decided by whichever first gets one of these:

- a live connection, `GET /api/sessions/{id}/live`, by the session's ID
- someone new entering, `POST /api/sessions/{code}/enter`, by its code

A load balancer can't send both to the same server by looking at the address, because one names
the ID and the other the code. Entering can't simply take the ID instead: the code is the
invitation, and the ID isn't secret enough to stand in for it. These are the ways to do it:

- **A. The load balancer sends each session to one server.** Entering by code answers with the
  ID, and a short-lived ticket signed by the server, which proves the code was known. Whoever is
  new then enters at `POST /api/sessions/{id}/enter` with the ticket. Everything that runs a
  session is then under `/api/sessions/{id}/`, and the load balancer hashes the ID in the path,
  consistently, as HAProxy and nginx can. Adding or removing a server moves some sessions once, and
  their people connect again once.
  Little code, one rule in the load balancer, no extra hop.
- **B. Servers pass requests to the server that runs the session.** A server records itself as
  the session's holder, next to `held_until`, with an address the others can reach. Another that
  gets a request or a live connection for it passes it on, relaying the connection. Any load
  balancer works unchanged, at the cost of more code and an extra hop for whatever arrives at the
  wrong server.

Chosen: A, on 2026-12-26. It is the smaller change; B would suit hosting where the load balancer
can't be configured.

Changing a session's code, choosing other files for it, deleting it, or someone leaving every
session reaches the server that runs the session through `NOTIFY` too (`notices::nudge`), so it
is noticed at once rather than at that server's next look.
