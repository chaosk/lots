# Quickstart: Checking Accounts

`scripts/check` runs every step below in a browser, with a stand-in for Discord.

## Prerequisites

Rust (version set in `rust-toolchain.toml`), cargo-leptos, Docker, and Node for the browser tests. Copy
`.env.example` to `.env`.

```bash
docker compose up -d
scripts/dev
```

Development emails go to the local mail catcher, not to real inboxes. Automated checks:

```bash
scripts/check
```

The browser tests use databases of their own, and remake them each time.

## Walkthrough

1. **Sign in by email** on a new server. Pick a name. You are the first person, so you are the admin. The admin page is available.
2. **Use the same link again.** It is refused and a new one is offered.
3. **Sign up** in a second browser with another address. The admin page is refused.
4. **Ask for links repeatedly.** After the limit, the page says when to try again.
5. **Sign in with Discord**, if set up as in [SELF-HOSTING.md](../../SELF-HOSTING.md). Cancel once, then approve.
6. **Add email** to the Discord account. Both now open the same account.
7. **Try to add** an address that belongs to the other account. It is refused.
8. **Block** the second member while their page is open. Their next action signs them out, and they
   cannot sign in again. Restore them.
9. **Pause sign-ups.** A new address cannot join, but members can still sign in.
10. **Delete** the second account. Its address can then be used to sign up afresh.
11. **Try to delete** the only admin. It is refused.
12. **Play as a guest**, after restarting with `LOTS_GUESTS=true`. Give a nickname, then sign out. The
    admin page no longer lists the guest.
13. **Start without a way in**, with the email, Discord and guest settings empty. LOTS refuses and says why.

Details are in [contracts/http.md](contracts/http.md) and [data-model.md](data-model.md).
