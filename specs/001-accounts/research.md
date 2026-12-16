# Research: Accounts

## Stack and layout

- **Decision**: Follow the owner's `marian` project: diesel 2.4, diesel_async with deadpool,
  Leptos built by cargo-leptos, axum, chrono and version 7 UUIDs.
- **Rationale**: The owner chose diesel_async and pointed to `marian`. It already solves Discord
  sign-in, devices, page security, migrations and database tests in this stack.
- **What is kept**: no libpq or OpenSSL, migrations built into the program, one Postgres schema per
  test, and a content security policy that allows only the page's own scripts.
- **What differs**: LOTS adds email sign-in, stores only hashes of sign-in codes, and asks Discord
  for `identify` alone.
- **Alternatives considered**: sqlx (the first plan; queries are checked against a running
  database rather than the schema in code).

## Build sign-in or use a service

- **Decision**: Build it in the server.
- **Rationale**: Two methods and no passwords keep it small, and self-hosting needs no other
  service.
- **Alternatives considered**: A hosted sign-in service (cost, and sends members' data elsewhere);
  a self-hosted identity server (another large service to run).

## Discord

- **Decision**: The standard OAuth authorization code flow with the `identify` scope only. Read
  the Discord ID, then discard Discord's tokens.
- **Rationale**: LOTS needs to know only who the person is (FR-014).
- **Safeguard**: A single-use random value ties each return from Discord to the browser that
  started it. At most 60 attempts an hour start from one network address.

## Email links

- **Decision**: A random 256-bit code, stored only as a hash. It goes in the part of the address
  after `#`, which browsers do not send to servers. The page then asks the person to confirm.
- **Rationale**: This keeps codes out of server logs, and email scanners that open links cannot
  use them up.
- **Delivery**: Standard SMTP, so any email provider works.

## Signed-in devices

- **Decision**: A random 256-bit code in a secure, HTTP-only, SameSite cookie. The database stores
  its hash, and each request checks it.
- **Rationale**: Sign-out and blocking work immediately. Self-contained tokens would keep working
  until they expired.
- **Other sites**: Requests that change something must come from the LOTS address.

## Linking methods

- **Decision**: Never join accounts automatically, even if the addresses match.
- **Rationale**: Automatic joining is a common route to account takeover. Adding a method while
  signed in is clear and safe.
- **Safeguard**: An emailed link that adds an address works only where the account that asked is
  signed in. Otherwise someone could be led to add their address to another person's account.

## Request limits

- **Decision**: Count requests in PostgreSQL. Start with 5 emails an hour per address and 20 per
  network address.
- **Rationale**: Works across several servers without another service.
- **Note**: Behind a proxy, the real network address is read only from proxies named in settings.

## First admin

- **Decision**: Whoever signs in while the server has no admin becomes one. In practice this is the
  first person.
- **Rationale**: The owner chose this on 2026-12-16 because it needs no setting. There is always an
  admin afterwards, so it happens once.
- **Risk**: On a public address, a stranger could be first. The self-hosting guide says to sign in
  before sharing the address.
- **Alternatives considered**: A setting with the first admin's address (built first, then replaced).
