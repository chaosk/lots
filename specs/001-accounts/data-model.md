# Data Model: Accounts

All IDs are random UUIDs and are never reused. Times are in UTC.

| Item | Fields |
|---|---|
| **Account** | id, display name (empty until chosen), status, admin or not, created at |
| **Sign-in method** | id, account, kind (`discord` or `email`), identifier, added at |
| **Session** | id, account, code hash, signed in at, last used at, device description |
| **Email link** | id, address, code hash, purpose, account (when linking), expires at, used at |
| **Discord attempt** | id, code hash, purpose, account (when linking), return page, expires at |
| **Request count** | key, time window, count |
| **Server settings** | sign-ups open or paused |

## Rules

- A kind and identifier together are unique, so one Discord identity or address opens one account.
  This also prevents duplicates when someone signs up twice at once.
- Email addresses are stored trimmed and in lower case.
- Display names are 1-40 characters after trimming. Control characters are refused.
- An account keeps at least one sign-in method, and the server at least one active admin.
- Purpose is `sign in` or `link`. Deletion needs no link of its own: it looks at when the session
  began.
- A device description is only the browser and system, such as "Firefox on Windows".
- Request counts are kept under a hash of their key, so they hold no addresses.

## Account status

```text
(first sign-in) -> active <-> blocked
                   active -> deleted (row removed)
```

- Blocking deletes the account's sessions. Its sign-in methods stay attached, so they cannot be
  used to sign up again.
- Deleting removes the account and everything it owns, after a sign-in within the last 10 minutes.

## Lifetimes

| Item | Ends |
|---|---|
| Session | 30 days after last use, or on sign-out, blocking or deletion |
| Email link | After 15 minutes, on use, or when a newer one is requested |
| Discord attempt | After 10 minutes, or on use |

Expired items are removed daily. "Last used" is updated at most once an hour.
