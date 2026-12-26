# Running your own LOTS server

You need a computer with Docker, a domain name that points to it, and at least one way for people
to get in:

- **Email**, which needs an account with an email sending service. See section 2.
- **Discord**. See section 3.
- **Guests**, who only give a nickname. See section 4.

## 1. Settings

Copy `.env.example` to `.env` and change these:

| Setting | Value |
|---|---|
| `LOTS_PUBLIC_URL` | The address people open, such as `https://lots.example.org` |
| `LOTS_SMTP_URL` | From your email service. See below. Empty for a server without email |
| `LOTS_MAIL_FROM` | The sender, in quotes, such as `"LOTS <lots@example.org>"`. Empty for a server without email |
| `LOTS_TRUSTED_PROXIES` | The network your HTTPS proxy connects from. See below |
| `LOTS_DB_PASSWORD` | A long password of letters and digits. Choose it before the first start |

LOTS refuses to start when something is missing or unusable, and names the setting.
`DATABASE_URL` and `LOTS_LISTEN` are set by `compose.yaml`.
To call the site something else, set `LOTS_NAME` (at most 40 characters). Titles, pages and emails use it in place of LOTS; set the sender in `LOTS_MAIL_FROM` to match.
With many sessions at once, raise `LOTS_DATABASE_CONNECTIONS` (10 by default), within what Postgres allows.
Scripts can be imported from a link, which the server then fetches: only `https` links to public addresses. Set `LOTS_PRIVATE_LINKS=true` to also allow `http` and your own network, only on a server nobody else uses.

`.env` holds passwords. Keep it private and out of version control.

## 2. Email (optional)

Any service that accepts SMTP works. Encryption is chosen by the start of the address:

- `smtps://user:password@smtp.example.org:465`
- `smtp://user:password@smtp.example.org:587?tls=required`

Write special characters in the user name or password as percent codes, such as `%40` for `@`.

Add the SPF, DKIM and DMARC records your service gives you to your domain, or sign-in emails will
often land in spam.

With both `LOTS_SMTP_URL` and `LOTS_MAIL_FROM` empty, there is no email sign-in. If you turn it off
on a server that had it, people whose only way in was email can't sign in any more, so ask them to
add Discord on their account page first.

## 3. Discord (optional)

1. Open the Discord developer portal and create an application.
2. Under OAuth2, add the redirect `https://lots.example.org/auth/discord/callback`, with your
   own address.
3. Copy the client ID and client secret into `LOTS_DISCORD_CLIENT_ID` and
   `LOTS_DISCORD_CLIENT_SECRET`.

No bot or other permission is needed. LOTS asks Discord only who someone is. With both settings
empty, the Discord button is hidden.

## 4. Guests (optional)

Set `LOTS_GUESTS=true` to let people play with only a nickname and, if they like, pronouns. It is
off by default. Guests can do what members can, running sessions included, but:

- A guest exists in one browser. Signing out, or not visiting for 24 hours, deletes them and
  everything they made.
- A guest can't be an admin, or become a member later. On a server with only guests there are no
  admins, so nobody can block people or pause sign-ups.
- A blocked guest can come back as another one. Pausing sign-ups keeps out new guests too.

Anyone who finds your server can then use it, so keep its address among people you trust, or leave
guests off.

## 5. Start

```bash
docker compose up -d --build app
```

The first build takes a while. LOTS then answers on port 4000 of this computer only. Check it with
`curl http://127.0.0.1:4000/readyz`, which says `ok`.

## 6. HTTPS

Put a web server with a certificate in front of port 4000. With Caddy, which gets certificates by
itself, the whole configuration is:

```text
lots.example.org {
    reverse_proxy 127.0.0.1:4000
}
```

Sessions use WebSocket connections under `/api/sessions/`. Caddy passes them on without more settings.
Other web servers may need them switched on, and must keep the `Origin` header. If boards never get
past "Opening the session…", look there first.

LOTS limits sign-in requests by network address, so it must know which connections come from your
proxy. Docker shows them as coming from its own network. Find that network with:

```bash
docker network inspect lots_default --format '{{(index .IPAM.Config 0).Subnet}}'
```

Put the answer in `LOTS_TRUSTED_PROXIES`, then run the start command again. Without it, everyone
shares one limit. Never list a network that people can connect from directly.

## 7. Voice and video (optional)

Sound and pictures go through LiveKit, a second program that comes with LOTS. Without it, leave its four settings
empty and use another app to talk.

It needs an address of its own with HTTPS, and two ports that people reach directly. Open **7881 (TCP)** and
**7882 (UDP)** in your firewall, and add to the Caddy configuration:

```text
voice.example.org {
    reverse_proxy 127.0.0.1:7880
}
```

Then set these in `.env`:

| Setting | Value |
|---|---|
| `LOTS_LIVEKIT_URL` | That address, starting with `wss://`, such as `wss://voice.example.org` |
| `LOTS_LIVEKIT_API` | `http://voice:7880`. `compose.yaml` sets it for LOTS itself |
| `LOTS_LIVEKIT_KEY` | Any name, such as `lots` |
| `LOTS_LIVEKIT_SECRET` | At least 32 random letters and digits. `openssl rand -hex 32` makes some |
| `LOTS_LIVEKIT_IP` | Your server's public IP address |
| `LOTS_LIVEKIT_OPEN_TO` | `0.0.0.0`, so that the two ports are open to everyone |

Start both:

```bash
docker compose up -d --build voice app
```

Whoever knows the secret can listen to everyone, so never keep the one from `.env.example`. Port 6789, where LiveKit
counts its traffic for admins, stays closed to the outside.

**How much it sends**: your server sends each person their own copy of every voice and picture. A group of 12 with
cameras needs roughly 20 Mbit/s of upload, by estimate. 23 voices, 12 cameras and 72 listeners used 120-150 Mbit/s in a
trial, and less than two processor cores. Sound alone needs very little.

**If nobody hears anything**: the page says "Voice isn't working right now" when LOTS or a browser can't reach LiveKit.
Look at `docker compose logs voice`, then at the two ports, then at `LOTS_LIVEKIT_IP`. Some offices and schools block
everything except ordinary web pages. People there can play but not talk.

LOTS never records sound or pictures, and people don't learn each other's network addresses.

## 8. First admin

The first person to sign in becomes the admin, so **sign in yourself before you share the address**.
Check that you can see the Admin page. If you can't, someone was faster: stop LOTS, delete its
database and start again. Choose other admins on the Admin page.

Anyone who can open your server can sign up. Admins can pause sign-ups and block members.

## Sessions are temporary

A session is deleted 15 minutes after its last storyteller leaves, whether a game is being played or
not. Stopping LOTS loses nothing that was confirmed, and after a restart there is at least a minute
to come back. Rules packs and scripts stay until their owner deletes them.

Character pictures come from the addresses in people's scripts, so browsers load them from those sites.

## Keeping it running

- **Update**: get the new version, then run the start command again. The database updates itself.
- **Back up**: `docker compose exec -T db pg_dump -U lots lots > lots.sql`. The file holds email
  addresses, so keep it private.
- **Logs**: `docker compose logs app`. They leave out email addresses, sign-in codes and network
  addresses. In a terminal they are plain text, and anywhere else one JSON object a line; set
  `LOTS_LOG_FORMAT` to `text` or `json` to choose. `RUST_LOG=debug` adds each database query.
- **Traces and metrics**: see [Monitoring](#monitoring).
- **Another database**: LOTS connects to PostgreSQL without encryption, so keep both on the same
  private network.
- **More than one LOTS server**: they can share one database. Send everything under
  `/api/sessions/<id>/` for the same session to the same server, for example by hashing that part
  of the address at your load balancer. Chat, name changes and sign-outs reach every server, and
  if a server stops, another counts its sessions down. Two servers that run the same session at
  once keep making its boards reconnect.

## Monitoring

`/healthz` answers while LOTS runs, and `/readyz` while it can also reach the database.

LOTS can send traces and metrics with OpenTelemetry (OTLP over HTTP) to a collector or a service
such as Grafana, Honeycomb or Jaeger. Nothing is sent unless you set an address:

| Setting | What it is |
|---|---|
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Where traces go, such as `http://collector:4318` |
| `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` | Where metrics go, in full, such as `http://collector:4318/v1/metrics`. Separate, because many trace stores take no metrics |
| `OTEL_EXPORTER_OTLP_HEADERS` | Optional, such as `x-api-key=…` for a hosted service |
| `OTEL_SERVICE_NAME` | Optional. `lots` unless you set it |

A trace holds each request, named by its route rather than its address, each move on a board, and
the database queries they made, with their values left out. When a page fails in someone's browser,
the error is sent back and joins the trace of the request that drew the page. Traces never hold
what people wrote, their email addresses, their network addresses or session codes.

The metrics are:

| Metric | What it counts |
|---|---|
| `lots.commands` | Moves on boards, by `kind` and `outcome` (accepted, warned, rejected, failed) |
| `lots.command.duration` | How long each took, in seconds, by `kind` and `outcome` |
| `lots.windows` | Board windows open now |
| `lots.sessions.running` | Sessions this server is running |
| `lots.browser.errors` | Pages that failed in a browser, by `kind` (hydration or panic) |
| `lots.session.save.duration` | How long writing a session to the database took, in seconds |
| `lots.session.state.size` | How many bytes of a session each save wrote, night messages apart |
| `lots.session.show.duration` | How long making and sending everyone's view of a change took, in seconds |
| `lots.session.check.duration` | How long a running session's look at the database took, in seconds. Each looks every 3 seconds |
| `lots.message.size` | Messages sent on live connections, and their bytes |
| `lots.windows.behind` | Live connections let go of because the browser didn't keep up |
| `lots.sessions.overtaken` | Times a running session found it had been changed elsewhere, so everyone in it connected again. Choosing other files for a session does this on purpose. With more than one server, more than that means a session's people reach different servers |
| `lots.db.connections` | Database connections, by `state` (busy or idle). At most `LOTS_DATABASE_CONNECTIONS` |
| `lots.db.waiting` | Tasks waiting for a database connection. More than none for long means the pool is too small |
