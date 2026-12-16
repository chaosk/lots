# Tasks: Accounts

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/http.md](contracts/http.md), [quickstart.md](quickstart.md)

**Tests**: Included, because the plan requires them. Write each story's tests first and see them fail.

**Format**: `[ID] [P?] [Story?] Description`. `[P]` means the task can be done alongside others next to it.

## Phase 1: Setup

- [ ] T001 Create the Cargo workspace with `crates/lots-core`, `crates/lots-server` and `crates/lots-web` in `Cargo.toml`, with shared lint settings
- [ ] T002 [P] Pin Rust 1.100 and the `wasm32-unknown-unknown` target in `rust-toolchain.toml`
- [ ] T003 [P] Add PostgreSQL and a mail catcher for development in `compose.yaml`
- [ ] T004 [P] Add every setting from contracts/http.md, with safe development values, in `.env.example`, and exclude `.env` and build output in `.gitignore`
- [ ] T005 [P] Set up Playwright in `e2e/package.json` and `e2e/playwright.config.ts`
- [ ] T006 Add one script that formats, lints, builds and tests everything in `scripts/check.sh`

## Phase 2: Foundations

Every story depends on this phase.

- [ ] T007 Load and check settings, naming any that are missing without printing secrets, in `crates/lots-server/src/config.rs`
- [ ] T008 Create the tables and uniqueness rules from data-model.md in `crates/lots-server/migrations/0001_accounts.sql`
- [ ] T009 Start the server, run migrations, serve the browser app and answer `/health` in `crates/lots-server/src/main.rs` and `crates/lots-server/src/app.rs`
- [ ] T010 [P] Define the shared request, response and error types from contracts/http.md in `crates/lots-core/src/protocol.rs`
- [ ] T011 Turn every error into the statuses and codes in contracts/http.md in `crates/lots-server/src/error.rs`
- [ ] T012 [P] Create random codes and their hashes in `crates/lots-server/src/accounts/codes.rs`
- [ ] T013 Build the test setup, with a fresh database per test and a controllable clock, in `crates/lots-server/tests/support/mod.rs`
- [ ] T014 Write failing tests for session expiry, sign-out and refusal of requests from other sites in `crates/lots-server/tests/sessions.rs`
- [ ] T015 Implement sessions, the cookie and the signed-in check, following `data-model.md` Session.code hash and Session.last used at, in `crates/lots-server/src/accounts/sessions.rs`
- [ ] T016 Refuse changes that do not come from the LOTS address in `crates/lots-server/src/accounts/origin.rs`
- [ ] T017 Implement request limits, reading the network address only through trusted proxies, in `crates/lots-server/src/accounts/limits.rs`
- [ ] T018 Build the browser app shell with routing, request handling and error messages in `crates/lots-web/src/main.rs` and `crates/lots-web/src/api.rs`

**Checkpoint**: The server runs, serves an empty app and passes its session tests.

## Phase 3: Email links (User Story 3, P1)

**Goal**: Sign in with a single-use email link.

**Independent test**: Request a link, use it, then try to use it again.

This comes before User Story 1 because creating an account needs a working sign-in method, and this one can be tested without outside services.

- [ ] T019 [P] [US3] Write failing tests for using, reusing, replacing and expiring links, identical answers for known and unknown addresses, and limits in `crates/lots-server/tests/email_sign_in.rs`
- [ ] T020 [US3] Send email over SMTP and report failures in `crates/lots-server/src/email.rs`
- [ ] T021 [US3] Find or create accounts by sign-in method, safely when two requests arrive at once, following `data-model.md` Sign-in method.kind and Sign-in method.identifier, in `crates/lots-server/src/accounts/store.rs`
- [ ] T022 [US3] Implement requesting and confirming links, following `data-model.md` Email link.address, Email link.purpose, Email link.expires at and Email link.used at, in `crates/lots-server/src/accounts/email_links.rs`
- [ ] T023 [US3] Build the sign-in page and the link confirmation page, removing the code from the address bar once read, in `crates/lots-web/src/pages/sign_in.rs`
- [ ] T024 [US3] Test the whole journey through the mail catcher in `e2e/tests/email-sign-in.spec.ts`

## Phase 4: Create an account (User Story 1, P1) 🎯 MVP

**Goal**: A new person signs in and picks a name.

**Independent test**: Sign in with a new identity, pick a name, sign in again and reach the same account.

- [ ] T025 [P] [US1] Write failing tests for first sign-in, returning without a name and name rules in `crates/lots-server/tests/welcome.rs`
- [ ] T026 [US1] Implement reading the account and setting its name, following `data-model.md` Account.display name, in `crates/lots-server/src/accounts/profile.rs`
- [ ] T027 [US1] Require a name before any other signed-in request in `crates/lots-server/src/accounts/sessions.rs`
- [ ] T028 [US1] Build the welcome page in `crates/lots-web/src/pages/welcome.rs`
- [ ] T029 [US1] Test sign-up, leaving early and returning in `e2e/tests/welcome.spec.ts`

**Checkpoint**: Anyone can create an account and sign back in to it.

## Phase 5: Discord (User Story 2, P1)

**Goal**: Sign in with Discord.

**Independent test**: Sign in, sign out and sign in again, and reach the same account.

- [ ] T030 [P] [US2] Build a fake Discord for tests in `crates/lots-server/tests/support/discord.rs`
- [ ] T031 [US2] Write failing tests for success, cancelling, outages, reused attempts and unsafe return pages in `crates/lots-server/tests/discord_sign_in.rs`
- [ ] T032 [US2] Implement the Discord exchange with the `identify` scope only, discarding its tokens, in `crates/lots-server/src/discord.rs`
- [ ] T033 [US2] Implement starting and finishing sign-in, following `data-model.md` Discord attempt.purpose, Discord attempt.return page and Discord attempt.expires at, in `crates/lots-server/src/accounts/discord_sign_in.rs`
- [ ] T034 [US2] Add the Discord button and its error messages, hidden when Discord is not set up, in `crates/lots-web/src/pages/sign_in.rs`

**Checkpoint**: All P1 stories work.

## Phase 6: Manage an account (User Story 4, P2)

**Goal**: Change the name, link a second method and sign out of devices.

**Independent test**: Link email to a Discord account, sign in with each, then sign out everywhere.

- [ ] T035 [P] [US4] Write failing tests for linking, methods already in use, removing the last method and signing out everywhere in `crates/lots-server/tests/manage_account.rs`
- [ ] T036 [US4] Implement linking and removing methods in `crates/lots-server/src/accounts/methods.rs`
- [ ] T037 [US4] List and end sessions, following `data-model.md` Session.device description, in `crates/lots-server/src/accounts/sessions.rs`
- [ ] T038 [US4] Build the account page in `crates/lots-web/src/pages/account.rs`
- [ ] T039 [US4] Test linking and signing out everywhere in `e2e/tests/account.spec.ts`

## Phase 7: Look after the server (User Story 5, P2)

**Goal**: Admins block and restore members, and pause sign-ups.

**Independent test**: Block a signed-in member, then pause sign-ups and try to create an account.

- [ ] T040 [P] [US5] Write failing tests for the first admin, blocking, restoring, the last admin, paused sign-ups and refusal of non-admins in `crates/lots-server/tests/admin.rs`
- [ ] T041 [US5] Make the person named in the settings the first admin in `crates/lots-server/src/accounts/first_admin.rs`
- [ ] T042 [US5] Implement finding, blocking and restoring members and changing admins, following `data-model.md` Account.status, in `crates/lots-server/src/accounts/admin.rs`
- [ ] T043 [US5] Apply paused sign-ups to both sign-in methods in `crates/lots-server/src/accounts/store.rs`
- [ ] T044 [US5] Build the admin page in `crates/lots-web/src/pages/admin.rs`
- [ ] T045 [US5] Test blocking a member whose page is open in `e2e/tests/admin.spec.ts`

## Phase 8: Delete an account (User Story 6, P3)

**Goal**: Permanently delete an account.

**Independent test**: Delete an account and confirm that its details are gone and its sign-in no longer opens it.

- [ ] T046 [P] [US6] Write failing tests for deletion, the recent sign-in check and the last admin in `crates/lots-server/tests/delete_account.rs`
- [ ] T047 [US6] Implement deletion, following `data-model.md` Session.signed in at, in `crates/lots-server/src/accounts/delete.rs`
- [ ] T048 [US6] Add deletion, with an explanation and confirmation, to `crates/lots-web/src/pages/account.rs`

## Phase 9: Finish

- [ ] T049 Remove expired items daily in `crates/lots-server/src/accounts/cleanup.rs`
- [ ] T050 [P] Test that logs, pages and errors never contain codes, addresses or Discord names they should not in `crates/lots-server/tests/privacy.rs`
- [ ] T051 [P] Make every page usable by keyboard and screen reader, and check it in `e2e/tests/accessibility.spec.ts`
- [ ] T052 [P] Add the app to `compose.yaml` with a `Dockerfile` for self-hosting
- [ ] T053 Write instructions for Discord, email, HTTPS and the first admin in `docs/self-hosting.md`
- [ ] T054 Complete every step in `specs/001-accounts/quickstart.md` and fix what fails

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
