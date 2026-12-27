# Feature Specification: Public library

**Feature Branch**: `008-public-library`

**Created**: 2026-12-27

**Status**: Draft

**Input**: User description: "add a public library feature: it should be possible to maintain a public list of rules packs and scripts (by an admin)"

## Context

Each member's rules packs and scripts are their own, and nobody else can tell they exist ([002](../002-storyteller-board/spec.md), FR-001, FR-050, FR-051). On a server where people play together, each of them imports the same files. This feature lets an admin keep a list of files that every member can play with, without importing them.

The owner decided on 2026-12-27:

- Members choose a public file directly, as if it were in their library. They don't take a copy, so an admin's new version reaches them, and sessions keep the version they play with, as for any file.
- An admin makes a file public from their own library, so importing, checking and replacing stay as they are.
- Members who can have a library (signed in, with a display name) see the public files. Guests and people signed out don't.

LOTS still comes without games (Principle I). The public files are the admin's, brought by them for their server, as each member's are theirs.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An admin makes a file public (Priority: P1)

An admin imports a rules pack and a script into their library, as any member does, then makes the script public. Its rules pack becomes public with it. Every member now finds both in their library and in a session's files, marked as public.

**Why this priority**: It is the whole feature. Without it, every member imports the same files.

**Independent Test**: As an admin, import the example and make its script public. As another member, check that both files show as public in the library, that they can be opened and downloaded, and that a session can start a game with them.

**Acceptance Scenarios**:

1. **Given** an admin with a script in their library, **When** they make it public, **Then** it and its rules pack are public, and the admin's library says so.
2. **Given** a public file, **When** a member opens their library or a session's files, **Then** they see it with their own files, marked as public, and can open it, download it and play with it.
3. **Given** a public file, **When** a member who isn't its owner tries to change, replace, delete it or make it public or private, **Then** nothing changes. An admin who isn't its owner can only make it private.
4. **Given** a member who isn't an admin, **When** they look at their own files, **Then** they have no way to make one public, and the server refuses if they try.
5. **Given** a public rules pack, **When** a member imports a script, **Then** they can read it with the public pack. The script is theirs, and private.
6. **Given** a member chose public files in their last session, **When** they create a session, **Then** it starts with those files, as long as they are still public (002 FR-047).

---

### User Story 2 - An admin keeps the list up to date (Priority: P2)

An admin brings out a new version of a public file, or takes one out of the public list. Members see the change at once. Sessions that already play with a file keep the version they have.

**Why this priority**: A list that can only grow goes out of date.

**Independent Test**: Make a script public, start a session with it as another member, then replace the script and make it private. Check that the session still plays the version it had, and that the file is gone from the other member's library.

**Acceptance Scenarios**:

1. **Given** a public file, **When** its owner imports a new version in its place, **Then** members see and choose the new version, and sessions that play with the old one keep it.
2. **Given** a public file, **When** any admin makes it private, **Then** members other than its owner no longer see it, and anyone who asks for it is answered as for a file that doesn't exist.
3. **Given** a public rules pack, **When** it is made private or deleted, **Then** every public script read with it is made private too, so no public script is left without its pack.
4. **Given** a member's own script read with a public rules pack, **When** that pack stops being public, **Then** the script stays in their library and says that its rules pack is gone, as when a member deletes their own pack.
5. **Given** an admin who owns public files, **When** they stop being an admin, **Then** their files stay public until an admin makes them private. **When** their account is deleted, **Then** their files go with it (001).

---

### Edge Cases

- **A script whose rules pack is gone**: it can't be made public, since nobody could play with it.
- **Searching**: a member's search finds public files too.
- **A member with no files of their own**: if there are public files, the library shows them instead of an empty shelf. The example is offered on an empty shelf only, and in every session without files, as now.
- **The library's limit of files**: counts a member's own files only.
- **The same file twice**: a member may import a file that is also public. They have their own copy, and see both.
- **Guests and people signed out**: they see nothing public, as they have no library.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: An admin MUST be able to make one of their own rules packs or scripts public, and any admin MUST be able to make any public file private. Nobody else MUST be able to do either.
- **FR-002**: Making a script public MUST make its rules pack public too. A script whose rules pack is gone MUST NOT be made public.
- **FR-003**: Every member with a library MUST see the public files alongside their own, in the library and in a session's files, each marked as public, and MUST be able to open, download and play with them as with their own (002 FR-050, FR-051).
- **FR-004**: Only a file's owner MUST be able to change, replace or delete it, public or not.
- **FR-005**: A member MUST be able to import a script read with a public rules pack. That script is theirs, and private.
- **FR-006**: When a rules pack stops being public, or is deleted, every public script read with it MUST stop being public too.
- **FR-007**: A file that isn't public, and isn't the asker's, MUST be answered as one that doesn't exist, as now.
- **FR-008**: A new session MUST start with the files its creator last chose if they are still theirs or still public (002 FR-047).
- **FR-009**: The library MUST say that public files are chosen by the server's admins, who are responsible for what is in them, as each member is for their own (002 FR-006).
- **FR-010**: A public file MUST NOT say who its owner is, except to its owner, who sees it as their own.

### Key Entities

- **Library file**: as in 002, and now public or not. Its owner stays the only one who changes it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A new member on a server with public files can start a game with them without importing anything, in as many clicks as with the example (002 SC-008).
- **SC-002**: An admin can make a file public, or private again, in two clicks from their library.
- **SC-003**: No request by a member who isn't an admin changes whether any file is public.

## Assumptions

- An admin's own library limit (100 files) is enough for what they make public.
