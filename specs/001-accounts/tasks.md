# Tasks: Accounts

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/http.md](contracts/http.md), [quickstart.md](quickstart.md)

**Tests**: Included, because the plan requires them. Write each story's tests first and see them fail.

**Format**: `[ID] [P?] [Story?] Description`. `[P]` means the task can be done alongside others next to it.

## Phase 1: Setup

- [X] T001 Create the Cargo workspace and the `types`, `app`, `frontend` and `server` crates in `Cargo.toml`, with the cargo-leptos settings
- [X] T002 [P] Pin Rust and the `wasm32-unknown-unknown` target in `rust-toolchain.toml`, and set the Leptos build flags in `.cargo/config.toml`
- [X] T003 [P] Add PostgreSQL and a mail catcher for development in `compose.yaml`
- [X] T004 [P] Add every setting from contracts/http.md, with safe development values, in `.env.example`, and exclude `.env` and build output in `.gitignore`
- [X] T005 [P] Set up Playwright in `e2e/package.json` and `e2e/playwright.config.ts`
- [X] T006 Add one script that checks formatting, lints, builds and tests everything in `scripts/check`, and one for development in `scripts/dev`

## Phase 2: Foundations

Every story depends on this phase.

- [X] T007 Load and check settings, naming any that are missing without printing secrets, in `src/config.rs`
- [X] T008 Create the tables and uniqueness rules from data-model.md in `migrations/`, and describe them for diesel in `src/schema.rs`
- [X] T009 Build the connection pool and run migrations in `src/store.rs`, and serve pages, `/healthz` and `/readyz` in `src/serve.rs` and `server/src/main.rs`
- [X] T010 [P] Define the shared request, response and error types from contracts/http.md in `types/src/lib.rs`
- [X] T011 Turn every error into the statuses and codes in contracts/http.md in `src/error.rs`
- [X] T012 [P] Create random codes and their hashes in `src/accounts/codes.rs`
- [X] T013 Build the test setup, with its own Postgres schema per test and a controllable clock, in `tests/support/mod.rs`
- [X] T014 Write failing tests for devices that are signed out with time, sign-out and refusal of requests from other sites in `tests/devices.rs`
- [X] T015 Implement signed-in devices, the cookie and the signed-in check, following `data-model.md` Device.code hash and Device.last used at, in `src/accounts/devices.rs`
- [X] T016 Refuse changes that do not come from the LOTS address in `src/accounts/origin.rs`
- [X] T017 Implement request limits, reading the network address only through trusted proxies, in `src/accounts/limits.rs`
- [X] T018 Build the page shell with routing, a content security policy, request handling and error messages in `app/src/lib.rs` and `app/src/api.rs`, started by `frontend/src/lib.rs`

**Checkpoint**: The server runs, serves an empty app and passes its sign-in tests.

## Phase 3: Email links (User Story 3, P1)

**Goal**: Sign in with a single-use email link.

**Independent test**: Request a link, use it, then try to use it again.

This comes before User Story 1 because creating an account needs a working sign-in method, and this one can be tested without outside services.

- [X] T019 [P] [US3] Write failing tests for using, reusing, replacing and expiring links, identical answers for known and unknown addresses, and limits in `tests/email_sign_in.rs`
- [X] T020 [US3] Send email over SMTP and report failures in `src/email.rs`
- [X] T021 [US3] Find or create accounts by sign-in method, safely when two requests arrive at once, following `data-model.md` Sign-in method.kind and Sign-in method.identifier, in `src/accounts/store.rs`
- [X] T022 [US3] Implement requesting and confirming links, following `data-model.md` Email link.address, Email link.purpose, Email link.expires at and Email link.used at, in `src/accounts/email_links.rs`
- [X] T023 [US3] Build the sign-in page and the link confirmation page, removing the code from the address bar once read, in `app/src/pages/sign_in.rs`
- [X] T024 [US3] Test the whole journey through the mail catcher in `e2e/tests/email-sign-in.spec.ts`

## Phase 4: Create an account (User Story 1, P1) 🎯 MVP

**Goal**: A new person signs in and picks a name.

**Independent test**: Sign in with a new identity, pick a name, sign in again and reach the same account.

- [X] T025 [P] [US1] Write failing tests for first sign-in, returning without a name and name rules in `tests/welcome.rs`
- [X] T026 [US1] Implement reading the account and setting its name, following `data-model.md` Account.display name, in `src/accounts/profile.rs`
- [X] T027 [US1] Require a name before any other signed-in request in `src/accounts/devices.rs`
- [X] T028 [US1] Build the welcome page in `app/src/pages/welcome.rs`
- [X] T029 [US1] Test sign-up, leaving early and returning in `e2e/tests/welcome.spec.ts`

**Checkpoint**: Anyone can create an account and sign back in to it.

## Phase 5: Discord (User Story 2, P1)

**Goal**: Sign in with Discord.

**Independent test**: Sign in, sign out and sign in again, and reach the same account.

- [X] T030 [P] [US2] Build a fake Discord for tests in `tests/support/discord.rs`
- [X] T031 [US2] Write failing tests for success, cancelling, outages, reused attempts and unsafe return pages in `tests/discord_sign_in.rs`
- [X] T032 [US2] Implement the Discord exchange with the `identify` scope only, discarding its tokens, in `src/discord.rs`
- [X] T033 [US2] Implement starting and finishing sign-in, following `data-model.md` Discord attempt.purpose, Discord attempt.return page and Discord attempt.expires at, in `src/accounts/discord_sign_in.rs`
- [X] T034 [US2] Add the Discord button and its error messages, hidden when Discord is not set up, in `app/src/pages/sign_in.rs`

**Checkpoint**: All P1 stories work.

## Phase 6: Manage an account (User Story 4, P2)

**Goal**: Change the name, link a second method and sign out of devices.

**Independent test**: Link email to a Discord account, sign in with each, then sign out everywhere.

- [X] T035 [P] [US4] Write failing tests for linking, methods already in use, removing the last method and signing out everywhere in `tests/manage_account.rs`
- [X] T036 [US4] Implement linking and removing methods in `src/accounts/methods.rs`
- [X] T037 [US4] List and sign out devices, following `data-model.md` Device.name, in `src/accounts/devices.rs`
- [X] T038 [US4] Build the account page in `app/src/pages/account.rs`
- [X] T039 [US4] Test linking and signing out everywhere in `e2e/tests/account.spec.ts`

## Phase 7: Look after the server (User Story 5, P2)

**Goal**: Admins block and restore members, and pause sign-ups.

**Independent test**: Block a signed-in member, then pause sign-ups and try to create an account.

- [X] T040 [P] [US5] Write failing tests for the first admin, blocking, restoring, the last admin, paused sign-ups and refusal of non-admins in `tests/admin.rs`
- [X] T041 [US5] Make the first person to sign in the admin in `src/accounts/admin.rs`
- [X] T042 [US5] Implement finding, blocking and restoring members and changing admins, following `data-model.md` Account.status, in `src/accounts/admin.rs`
- [X] T043 [US5] Apply paused sign-ups to both sign-in methods in `src/accounts/store.rs`
- [X] T044 [US5] Build the admin page in `app/src/pages/admin.rs`
- [X] T045 [US5] Test blocking a member whose page is open in `e2e/tests/admin.spec.ts`

## Phase 8: Delete an account (User Story 6, P3)

**Goal**: Permanently delete an account.

**Independent test**: Delete an account and confirm that its details are gone and its sign-in no longer opens it.

- [X] T046 [P] [US6] Write failing tests for deletion, the recent sign-in check and the last admin in `tests/delete_account.rs`
- [X] T047 [US6] Implement deletion, following `data-model.md` Device.signed in at, in `src/accounts/delete.rs`
- [X] T048 [US6] Add deletion, with an explanation and confirmation, to `app/src/pages/account.rs`

## Phase 9: Finish

- [X] T049 Remove expired items daily in `src/accounts/cleanup.rs`
- [X] T050 [P] Test that logs, pages and errors never contain codes, addresses or Discord names they should not in `tests/privacy.rs`
- [X] T051 [P] Make every page usable by keyboard and screen reader, and check it in `e2e/tests/accessibility.spec.ts`
- [X] T052 [P] Add the app to `compose.yaml` with a `Dockerfile` for self-hosting
- [X] T053 Write instructions for Discord, email, HTTPS and the first admin in `SELF-HOSTING.md`
- [X] T054 Complete every step in `specs/001-accounts/quickstart.md` and fix what fails

## Dependencies

```text
Setup -> Foundations -> Email links (US3) -> Create an account (US1)
                                                |-> Discord (US2) -> Manage an account (US4)
                                                |-> Look after the server (US5)
                                                `-> Delete an account (US6), after US4's page
All stories -> Finish
```

US5 can be done at the same time as US2 and US4, apart from the paused sign-up check for Discord (T043).

## Working in Parallel

- **Setup**: T002 to T005
- **Foundations**: T010 and T012
- **After US1**: the tests and server work for US2 and US5
- **Finish**: T050 to T052

## Strategy

1. **First usable version**: Phases 1 to 4. People can sign up by email and sign back in.
2. **Complete for the group**: add Discord and account management.
3. **Ready for open sign-up on the internet**: add admin controls, deletion and Phase 9. Do not open the server to the public before this.
