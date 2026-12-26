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

It reports what the browsers saw (how long a move took to be answered, how long a change took to
reach a spectator, and anything refused, unanswered or closed), what the server measured itself
(the metrics in SELF-HOSTING.md), and how large the saved sessions became. It fails if a move
went unanswered or a connection closed.

The browsers run in the same process as the server and share its processors, so the run says
nothing about the server's own use of processors and memory. In production, use the metrics.

Between runs, wait a minute: every connection of a run holds a port for a while after it closes.

## Results

On an Apple M1 Max (10 processors), with Postgres 17 in Docker on the same machine, 12 players and
5 spectators a game, 3 days, moves up to 2 seconds apart. The run lasts about 65 seconds.

| Games | Threads | Connections | Answer p50 / p99 / max | Change to a spectator, p99 | Commands a second | Saves a second | Waiting for a connection |
|---|---|---|---|---|---|---|---|
| 50 | 4 | 10 | 5 / 42 / 87 ms | 15 ms | 100 | 145 | in 2 of 602 looks |
| 100 | 2 | 10 | 7 / 92 / 292 ms | 10 ms | 194 | 280 | |
| 100 | 4 | 10 | 5 / 47 / 117 ms | 10 ms | 194 | 281 | in 15 of 623 looks, at most 42 |
| 200 | 4 | 10 | 53 / 1050 / 1626 ms | 11 ms | 368 | 505 | in 327 of 659 looks, at most 173 |
| 200 | 4 | 30 | 19 / 779 / 1202 ms | 25 ms | 379 | 534 | in 101 of 636 looks, at most 157 |

- The target holds with room to spare: at 100 games a move is answered within 47 ms at the 99th
  percentile.
- Between 100 and 200 games, the database is the limit. Moves wait for a connection, and more
  connections help little, because each save then takes longer (8 ms on average with 10, 13 ms
  with 30). A command is mostly its save: about 4 of its 6 ms at 100 games.
- Changes reach spectators quickly however busy it is, because showing them needs no database.
- A saved session is about 16 KB on average across a game, 25 KB after three days.
- There are more saves than commands, because the pointer saves at each seat it passes.

## Doing more on one server

In the order they help, as measured:

1. Fewer round trips for each save. Every save is a transaction, `BEGIN`, `UPDATE`, `COMMIT`,
   though most change only the session's row, which one `UPDATE` does as safely.
2. Raise `LOTS_DATABASE_CONNECTIONS` only as far as Postgres keeps up. Past that, saves only get
   slower.
3. A dedicated Postgres, tuned for many small writes (`synchronous_commit`, `wal_buffers`).
4. Fewer database looks while nothing happens. Each running session looks every 3 seconds
   (`CHECK_EVERY`), so 200 sessions make about 70 looks a second, and so does every server.

Leave alone what isn't measured to matter: making views (1 ms each), the size of what is sent
(about 280 bytes a message), and the saved session's size.

## More than one server

Principle V asks that growth mean more servers, not a redesign. Most of that is in place:

- Every confirmed change is saved, so any server can open a session where another left it
  (`tests/restart.rs`, `tests/many_servers.rs`).
- Sign-outs, new names and pictures, and chat reach every server through Postgres `LISTEN` and
  `NOTIFY` (`src/sessions/notices.rs`).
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

A is the smaller change. B suits hosting where the load balancer can't be configured.

Changing a session's code, choosing other files for it, deleting it, or someone leaving every
session is written to the database and noticed by the server that runs the session at its next
look, within 3 seconds. With more than one server, they should go through `NOTIFY` as well, so
that they are noticed at once.
