# Feature Specification: Accounts

**Feature Branch**: `001-accounts`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Accounts are a requirement and are built first. Sign in with Discord or an email link. Everyone needs an account. Anyone can sign up. Allow growth and moderation later without a redesign."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Create an account (Priority: P1)

Anyone opens LOTS, signs in for the first time with Discord or email, and picks a display name.

**Why this priority**: Nobody can use anything else until they have an account.

**Independent Test**: Sign in with a new identity, pick a name, then sign in again and reach the same account.

**Acceptance Scenarios**:

1. **Given** someone new, **When** they sign in by either method, **Then** an account is created and they choose a display name.
2. **Given** someone who stops before choosing a name, **When** they return, **Then** they are asked for it before anything else.
3. **Given** someone who already has an account, **When** they sign in, **Then** they reach that account and no new one is created.

---

### User Story 2 - Sign in with Discord (Priority: P1)

A member signs in with their Discord account.

**Why this priority**: The group already uses Discord, so this is the quickest way in.

**Independent Test**: Sign in, sign out and sign in again, and confirm that it is the same account.

**Acceptance Scenarios**:

1. **Given** a member with Discord linked, **When** they approve the sign-in on Discord, **Then** they return to LOTS signed in, on the page they first asked for.
2. **Given** someone cancels on Discord, **When** they return, **Then** they are not signed in and can try again or use email.
3. **Given** Discord is unavailable, **When** someone tries to use it, **Then** they see a clear message and the email option.

---

### User Story 3 - Sign in with an email link (Priority: P1)

A member enters their email address, receives a link and uses it to sign in. There are no passwords.

**Why this priority**: Not everyone wants to use Discord, and it is the way back in if Discord fails.

**Independent Test**: Request a link, use it, then try to use it again.

**Acceptance Scenarios**:

1. **Given** a member's email address, **When** they request a link and confirm on the page it opens, **Then** they are signed in on that device.
2. **Given** a link that has been used, replaced by a newer one or is over 15 minutes old, **When** it is opened, **Then** it does not work and a new one is offered.
3. **Given** any address, **When** a link is requested, **Then** the page gives the same answer whether or not an account exists.
4. **Given** repeated requests for the same address or from the same place, **When** a limit is reached, **Then** no more emails are sent for a while and the page says so.

---

### User Story 4 - Manage an account (Priority: P2)

A member changes their display name, links a second sign-in method and signs out of devices.

**Why this priority**: Members can play without this, but need it when something changes or a device is lost.

**Independent Test**: Link email to a Discord account, sign in with each, and sign out everywhere.

**Acceptance Scenarios**:

1. **Given** a signed-in member, **When** they change their display name, **Then** the new name appears wherever their account is shown.
2. **Given** a member with one sign-in method, **When** they add and confirm the other, **Then** either one opens the same account.
3. **Given** a method already linked to another account, **When** a member tries to add it, **Then** it is refused and neither account changes.
4. **Given** a member with two methods, **When** they remove one, **Then** it stops working. The last one cannot be removed.
5. **Given** a member signed in on several devices, **When** they sign out of all of them, **Then** every device needs a new sign-in.

---

### User Story 5 - Look after the server (Priority: P2)

An admin blocks or restores members, and can pause new sign-ups.

**Why this priority**: With open sign-up, this is the smallest set of controls for dealing with abuse.

**Independent Test**: Block a signed-in member, then pause sign-ups and try to create an account.

**Acceptance Scenarios**:

1. **Given** an admin has paused sign-ups, **When** a new person tries to join, **Then** no account is created and they are told why. Existing members can still sign in.
2. **Given** an active member, **When** an admin blocks them, **Then** they are signed out everywhere and cannot sign in or sign up again with the same methods.
3. **Given** a blocked member, **When** an admin restores them, **Then** they can sign in to the same account.
4. **Given** a member who is not an admin, **When** they try to use an admin page, **Then** they are refused.
5. **Given** a new server, **When** the first person signs in, **Then** they become an admin, and nobody after them does.

---

### User Story 6 - Delete an account (Priority: P3)

A member permanently deletes their account.

**Why this priority**: It is rarely needed in a group of friends, but people should be able to remove their data.

**Independent Test**: Delete an account and confirm that its details are gone and that its sign-in no longer works.

**Acceptance Scenarios**:

1. **Given** a signed-in member, **When** they ask to delete their account, **Then** they are told what will be removed and must confirm with a fresh sign-in.
2. **Given** a confirmed deletion, **When** it finishes, **Then** their email, Discord link, display name and saved content are removed.
3. **Given** the only admin, **When** they try to delete their account, **Then** they must first make someone else an admin.

---

### User Story 7 - Play as a guest (Priority: P3)

Where the server allows it, someone gives a nickname and optional pronouns and plays without signing in.

**Why this priority**: Most groups want accounts, but for a single evening signing up is a lot to ask.

**Independent Test**: Allow guests, open a session's link in a new browser, give a nickname, and sign out again.

**Acceptance Scenarios**:

1. **Given** a server that allows guests, **When** someone gives a nickname, **Then** they are on the page they came for, with that name.
2. **Given** a server that wasn't set up to allow guests, **When** someone opens it, **Then** guests aren't mentioned, and trying anyway is refused.
3. **Given** a guest, **When** they sign out, **Then** they are told first that this deletes them, and nothing of theirs is left after it.
4. **Given** a guest who hasn't visited for 24 hours, **When** the daily cleanup runs, **Then** they are deleted.
5. **Given** an admin has paused sign-ups, **When** someone tries to become a guest, **Then** they are refused and told why.

### Edge Cases

- **Email link opened on another device**: that device is signed in, not the one that asked.
- **Email software opens links automatically**: opening the link alone does not sign anyone in. The person must confirm on the page.
- **Discord and email share an address**: they are not joined automatically. The member signs in with one and adds the other.
- **Address typed with different capitals or spaces around it**: treated as the same address.
- **Two people with the same display name**: allowed. Accounts are told apart by a permanent ID.
- **The same person signs up twice at the same moment**: only one account is created.
- **A guest arrives before anyone has signed in**: the guest doesn't become an admin. The first person to sign in still does.
- **A server with only guests**: it has no admins.
- **Someone signs in over a guest in the same browser**: the guest can't be reached any more, and the daily cleanup deletes them.
- **Email is turned off on a server that had it**: links already sent stop working. An email address no longer counts as a way in when someone removes another.
- **The emailing service is down**: the page says the email could not be sent and offers Discord.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The system MUST let people sign in with Discord or with a single-use email link, and MUST NOT use passwords.
- **FR-002**: Anyone MUST be able to create an account by signing in for the first time, unless an admin has paused sign-ups.
- **FR-003**: Every page that shows or changes saved content MUST require a signed-in account.
- **FR-004**: Email links MUST expire after 15 minutes, work once, and need confirmation on the page they open.
- **FR-005**: Sign-in pages MUST NOT reveal whether an address or Discord account is registered, except to someone who has proved it is theirs.
- **FR-006**: The system MUST limit repeated sign-in requests by address and by origin.
- **FR-007**: Members MUST stay signed in for 30 days from their last visit, and guests for 24 hours. An open session counts as a visit. Members MUST be able to sign out of one or all devices.
- **FR-008**: Members MUST be able to change their display name, which is 1 to 40 characters. They MAY add pronouns of up to 30 characters, and remove them again.
- **FR-009**: Members MUST be able to link and remove sign-in methods, and MUST always keep at least one.
- **FR-010**: Admins MUST be able to find, block and restore members, pause and resume sign-ups, and make or remove other admins. There MUST always be at least one admin.
- **FR-011**: Blocking a member MUST take effect immediately on every device.
- **FR-012**: Members MUST be able to delete their account and its content.
- **FR-013**: Every account MUST have a permanent ID that never changes or gets reused.
- **FR-014**: The system MUST ask Discord only for the person's identity, and MUST NOT ask for access to their servers or messages.
- **FR-015**: Other members MUST see only a display name and any pronouns, never an email address or Discord name.
- **FR-016**: Pausing sign-ups MUST NOT affect existing members or guests.
- **FR-017**: Whoever runs the server MUST be able to choose which of email, Discord and guests it offers. Guests MUST be off unless they are turned on. The server MUST NOT start with none of the three.
- **FR-018**: A guest MUST need only a display name, and MAY add pronouns. A guest MUST NOT become an admin or gain a way to sign in.
- **FR-019**: A guest and everything they made MUST be deleted when they sign out, and within a day of being signed out in any other way. The system MUST limit how many guests one origin can make.

### Key Entities

- **Account**: A permanent ID, display name, optional pronouns, status (active or blocked) and whether it is an admin.
- **Sign-in method**: A Discord identity or confirmed email address, belonging to one account.
- **Device**: A browser that someone is signed in with, and when it was last used.
- **Sign-in link**: A single-use email link with an expiry.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A new member goes from opening LOTS to being signed in within two minutes by either method, not counting email delivery.
- **SC-002**: Every member of the group joins using only the address of the server.
- **SC-003**: In testing, no account can be created while sign-ups are paused.
- **SC-004**: A blocked member loses access on every open device within five seconds.
- **SC-005**: No page or error message in the test set shows one member another's email address or Discord name.

## Assumptions

- Anyone can sign up. A blocked person could return with a different email address or Discord account.
- The person running the server registers an application with Discord and provides an email sending service. LOTS will include setup instructions.
- LOTS keeps only what sign-in needs: a Discord ID, a confirmed email address, or both.
- Profile pictures, friends, reports and moderation tools are outside this feature.
- Deleting an account deletes the games, rules packs and scripts it owns. Feature 003 decides what happens to a game still in progress.
