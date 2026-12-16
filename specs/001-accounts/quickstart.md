# Quickstart: Checking Accounts

These commands describe the finished feature. Nothing is built yet.

## Prerequisites

Rust 1.100 with `wasm32-unknown-unknown`, Trunk, Docker, and Node for the browser tests. Copy
`.env.example` to `.env` and set the first admin's address.

```bash
rustup target add wasm32-unknown-unknown
docker compose up -d db mail
(cd crates/lots-web && trunk build)
cargo run -p lots-server
```

Development emails go to the local mail catcher, not to real inboxes. Automated checks:

```bash
cargo test --workspace
(cd e2e && npm ci && npx playwright test)
```

## Walkthrough

1. **Sign in by email** as the first admin. Pick a name. The admin page is available.
2. **Use the same link again.** It is refused and a new one is offered.
3. **Sign up** in a second browser with another address. The admin page is refused.
4. **Ask for links repeatedly.** After the limit, the page says when to try again.
5. **Sign in with Discord**, if set up. Cancel once, then approve.
6. **Add email** to the Discord account. Both now open the same account.
7. **Try to add** an address that belongs to the other account. It is refused.
8. **Block** the second member while their page is open. Their next action signs them out, and they
   cannot sign in again. Restore them.
9. **Pause sign-ups.** A new address cannot join, but members can still sign in.
10. **Delete** the second account. Its address can then be used to sign up afresh.
11. **Try to delete** the only admin. It is refused.

Details are in [contracts/http.md](contracts/http.md) and [data-model.md](data-model.md).
