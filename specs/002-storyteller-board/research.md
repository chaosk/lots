# Research: Storyteller Board

## Where the game lives

- **Decision**: On the server from the first feature. The browser holds no game of its own.
- **Rationale**: Remote play is the goal and needs a trusted server. Starting in the browser
  would mean moving saved games later and writing syncing code that is then thrown away.
- **Alternatives considered**: Browser storage (simpler now, replaced in feature 003); both with
  syncing (much more complex).

## Saving games

- **Decision**: Keep the live game in the memory of the server that owns it. After each change,
  replace one saved copy of the whole game.
- **Rationale**: The app needs crash recovery, but has no timeline or general undo, so past
  states have no use. A game is small and changes at the speed of people clicking, so saving all
  of it each time is cheap.
- **Alternatives considered**: A stored list of every change (more code, and only useful for a
  timeline); saving every few seconds (could lose confirmed changes).

## Database

- **Decision**: PostgreSQL through sqlx, including saved games.
- **Rationale**: Accounts, packs and scripts need a durable database anyway. Each save checks the
  game's version number, which stops two servers from writing to the same game.
- **Alternatives considered**:
  - Redis: suits temporary game data, but memory in the owning server is already faster. It
    needs stricter settings to avoid losing recent writes, and is a second service to run. It
    may be useful later for messages between servers.
  - SQLite: easier to self-host, but tied to one server.

## Browser framework

- **Decision**: Leptos, rendered in the browser, built with Trunk.
- **Rationale**: It is focused on the web, updates only what changed, and shares types with the
  server. Search engines do not need to read the app, so server rendering adds nothing.
- **Alternatives considered**: Dioxus (stronger for desktop and mobile apps, which are not
  planned); React with TypeScript (most ready-made components, but a second language).
- **Confidence**: Moderate. The published comparisons found were mostly blogs, and none covered
  drag and drop. The circle prototype is the real test.

## Dragging seats

- **Decision**: Pointer events, with our own hit testing. Every drag action also has a menu
  option.
- **Rationale**: Pointer events treat mouse, pen and touch alike. Menu options keep the board
  usable from a keyboard.
- **Alternatives considered**: Built-in HTML drag and drop (unreliable by touch); a JavaScript
  library (avoidable dependency).

## Sending updates

- **Decision**: Send the viewer's whole view when it changes. Send script content once.
- **Rationale**: A view is small. Comparing whole views is easy to test and cannot leak through
  a forgotten partial update.
- **Alternatives considered**: Sending only the differences (smaller, but each new kind of update
  could leak something).

## Identity

- **Decision**: Use the accounts and sessions from feature 001. Games, packs and scripts store
  their owner's account ID.
- **Rationale**: The owner chose to build accounts first, so no temporary identity is needed.

## Randomness and time

- **Decision**: The server supplies both to the core, and the game stores the results.
- **Rationale**: Tests are repeatable, and reopening a game never deals again.

## Script format

- **Decision**: Accept the documented fields, plus any team the rules pack defines. Keep unknown
  fields and report them.
- **Rationale**: The documented format has a fixed list of seven teams. Other games need their
  own.
- **Finding**: Night order lists can name steps that are not roles, such as dusk or a team
  learning its members. The rules pack therefore needs its own named night steps.

## Images

- **Decision**: Load HTTPS image links directly, without sending a referrer. Show a plain token
  if one fails.
- **For remote play**: Every player must load the same set of images. Loading only your own
  role's image would reveal it to the image's server and to anyone watching the traffic.
