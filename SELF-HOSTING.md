# Running your own LOTS server

You need a computer with Docker, a domain name that points to it, and an account with an email
sending service. Discord sign-in is optional.

## 1. Settings

Copy `.env.example` to `.env` and change these:

| Setting | Value |
|---|---|
| `LOTS_PUBLIC_URL` | The address people open, such as `https://lots.example.org` |
| `LOTS_SMTP_URL` | From your email service. See below |
| `LOTS_MAIL_FROM` | The sender, in quotes, such as `"LOTS <lots@example.org>"` |
| `LOTS_TRUSTED_PROXIES` | The network your HTTPS proxy connects from. See below |
| `LOTS_DB_PASSWORD` | A long password of letters and digits. Choose it before the first start |

LOTS refuses to start when something is missing or unusable, and names the setting.
`DATABASE_URL` and `LOTS_LISTEN` are set by `compose.yaml`.

`.env` holds passwords. Keep it private and out of version control.

## 2. Email

Any service that accepts SMTP works. Encryption is chosen by the start of the address:

- `smtps://user:password@smtp.example.org:465`
- `smtp://user:password@smtp.example.org:587?tls=required`

Write special characters in the user name or password as percent codes, such as `%40` for `@`.

Add the SPF, DKIM and DMARC records your service gives you to your domain, or sign-in emails will
often land in spam.

## 3. Discord (optional)

1. Open the Discord developer portal and create an application.
2. Under OAuth2, add the redirect `https://lots.example.org/auth/discord/callback`, with your
   own address.
3. Copy the client ID and client secret into `LOTS_DISCORD_CLIENT_ID` and
   `LOTS_DISCORD_CLIENT_SECRET`.

No bot or other permission is needed. LOTS asks Discord only who someone is. With both settings
empty, the Discord button is hidden.

## 4. Start

```bash
docker compose up -d --build app
```

The first build takes a while. LOTS then answers on port 4000 of this computer only. Check it with
`curl http://127.0.0.1:4000/readyz`, which says `ok`.

## 5. HTTPS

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

## 6. First admin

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
- **Logs**: `docker compose logs app`. They leave out email addresses and sign-in codes.
- **Another database**: LOTS connects to PostgreSQL without encryption, so keep both on the same
  private network.
