# Implementation Plan: Accounts

**Branch**: `001-accounts` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

## Summary

Let anyone sign in with Discord or a single-use email link, manage their account, and let admins
block members or pause sign-ups. As the first feature, this also sets up the Rust workspace,
database, server and browser app that every later feature uses.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024

**Primary Dependencies**: axum and tokio (server), diesel with diesel_async and deadpool
(database), reqwest (calls to Discord), lettre (email), Leptos with server rendering and hydration,
built by cargo-leptos (web app)

**Storage**: PostgreSQL

**Testing**: Server tests against a real PostgreSQL database and a fake Discord; Playwright for the
main journeys, with a local mail catcher

**Target Platform**: Linux container; current Chrome, Firefox and Safari

**Project Type**: Web application

**Performance Goals**: Pages respond within 200 ms, not counting Discord or email delivery

**Constraints**: No passwords. Secrets never appear in logs or web addresses sent to the server.
HTTPS is required outside local development

**Scale/Scope**: One group at first, with open sign-up. The design must allow several servers

## Constitution Check

Checked against constitution 1.0.0.

| Principle | Result |
|---|---|
| I. No third-party content | Pass. Only a plain text "Discord" button, with no copied branding |
| II. Hidden information | Pass. Members see only display names. Sign-in answers are the same for known and unknown addresses |
| III. The storyteller decides | Not affected |
| IV. Games are data | Not affected |
| V. Rooms are independent | Pass. Accounts have permanent IDs. Sessions and limits live in the database, so any server can handle any request |
| VI. Core rules tested first | Pass. No game rules here. Account rules are tested through the server's public requests |
| VII. Start simple | Pass. One program, one database, no extra services beyond email |

## Project Structure

### Documentation (this feature)

```text
specs/001-accounts/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/http.md
└── tasks.md              # created by /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                # Workspace, and the `lots` server library
src/                      # Server: settings, database, sign-in, HTTP
├── accounts/             # Sign-in, sessions, profiles, admin
├── serve.rs              # Routes and startup
├── store.rs              # Connection pool, migrations, test schemas
├── schema.rs             # Tables as diesel sees them
├── discord.rs
├── email.rs
└── config.rs
types/                    # Shapes shared by server and browser
app/                      # Leptos pages
frontend/                 # Starts the app in the browser
server/                   # The program itself
core/                     # Game rules, added by feature 002
migrations/               # SQL, built into the program
tests/                    # Server tests through HTTP
e2e/                      # Playwright tests
compose.yaml              # PostgreSQL and a mail catcher for development
SELF-HOSTING.md           # Discord, email and HTTPS setup
```

**Structure Decision**: The layout of the owner's `marian` project, which uses the same stack. Code
may be adapted from it, because the owner wrote it.

## Build Order

1. Workspace, database, server and an empty browser app, with automated checks
2. Accounts and sessions
3. Email links
4. Discord
5. Account page: name, sign-in methods, devices, deletion
6. Admin page: find, block, restore, pause sign-ups
7. Self-hosting instructions

## Risks

| Risk | Response |
|---|---|
| Sign-in emails land in spam | Document the sender setup. Discord remains an alternative |
| Open sign-up attracts abuse | Request limits, blocking and a pause switch. Later features must limit what one account can create |
| Someone takes over an account by linking methods | Link only while signed in, and only after proving control of the new method |

## Complexity Tracking

No violations.
