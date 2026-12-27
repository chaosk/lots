# Implementation Plan: Public library

**Branch**: `008-public-library` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

A library file gets a `public` mark. Reading a file (listing, opening, downloading, playing with it, reading a script with a pack) works for its owner or when it is public. Changing a file stays with its owner. Admins set the mark with one request per file.

## Technical Context

As in [002](../002-storyteller-board/plan.md): Rust, axum, diesel with Postgres, Leptos. No new dependencies.

## Constitution Check

- **I. No third-party content**: nothing ships. Public files are brought by a server's admins, who are told they are responsible for them (FR-009), as members are for their own.
- **II. Hidden information stays hidden**: library files hold no game state. A private file of someone else still answers as one that doesn't exist (FR-007), and no answer says who owns a public file (FR-010). Each viewer is tested: owner, member, other admin, signed out.
- **IV. Games are data**: public files are the same rules packs and scripts, read the same way.
- **VII. Start simple**: one column, one request, no copies.

## Design

- **Storage**: migration `20270102090000_public_library` adds `library.public boolean NOT NULL DEFAULT false`, with a partial index for listing public files.
- **Server** (`src/sessions/library.rs`):
  - `readable` (owner or public) for reading; `find` (owner only) for replacing and deleting.
  - `PUT /api/packs/{id}/public` and `PUT /api/scripts/{id}/public` with `{ "public": bool }`. Only admins (`NotAdmin` otherwise). Making public needs ownership, and a script brings its pack (FR-002). Making private works on any public file, and a pack takes its public scripts with it (FR-006), as deleting it does.
  - Lists hold the member's own files first, then public ones of others, each marked `public` and `theirs`.
  - A last choice that is no longer readable starts a session without files (FR-008).
- **Client**: the library marks public files and offers owner actions only on the member's own; admins get "Make public" or "Make private". File pickers group "Yours" and "Public" when there are public files of others.

## Testing

- `tests/public_library.rs`: each viewer, the pack and script rules, deletion, last choices.
- `e2e/tests/admin.spec.ts`: an admin publishes the example, a member sees it and can't change it, a session offers it, and taking the pack out takes the script with it. It runs on the admin tests' own server, as public files show in every member's library.
