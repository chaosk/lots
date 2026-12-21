# Data Model: Accounts

All IDs are random UUIDs and are never reused. Times are in UTC.

| Item | Fields |
|---|---|
| **Account** | id, display name (empty until chosen), pronouns (optional), status, admin or not, guest or not, created at |
| **Sign-in method** | id, account, kind (`discord` or `email`), identifier, added at |
| **Device** | id, account, code hash, signed in at, last used at, name |
| **Email link** | id, address, code hash, purpose, account (when linking), expires at, used at |
| **Discord attempt** | id, code hash, purpose, account (when linking), return page, expires at |
| **Request count** | key, time window, count |
| **Server settings** | sign-ups open or paused |

## Rules

- A kind and identifier together are unique, so one Discord identity or address opens one account.
  This also prevents duplicates when someone signs up twice at once.
- Email addresses are stored trimmed and in lower case.
- Display names are 1-40 characters after trimming. Control characters are refused.
- Pronouns are at most 30 characters after trimming, with the same rule. Blank ones are none.
- An account keeps at least one sign-in method that the server offers. Once someone has signed in, the
  server keeps at least one active admin.
- A guest has no sign-in method, only one device, and is never an admin. Being a guest never changes.
- Purpose is `sign in` or `link`. Deletion needs no link of its own: it looks at when the device
  began.
- A device description is only the browser and system, such as "Firefox on Windows".
- Request counts are kept under a hash of their key, so they hold no addresses.

## Account status

```text
(first sign-in) -> active <-> blocked
                   active -> deleted (row removed)
```

- Blocking signs out the account's devices. Its sign-in methods stay attached, so they cannot be
  used to sign up again.
- Deleting removes the account and everything it owns, after a sign-in within the last 10 minutes.
- Adding or removing a sign-in method also needs a sign-in within the last 10 minutes. Every email
  address of the account is told of the change, and so is an address that was removed.
- Signing out deletes a guest at once. A guest left without a device in another way, such as by
  blocking or after 24 hours, is deleted by the daily cleanup.

## Lifetimes

| Item | Ends |
|---|---|
| Device | 30 days after last use, or 24 hours for a guest, or on sign-out, blocking or deletion |
| Email link | After 15 minutes, on use, or when a newer one is requested |
| Discord attempt | After 10 minutes, or on use |

Expired items are removed daily. "Last used" is updated at most once an hour, and
an open session counts as use.
