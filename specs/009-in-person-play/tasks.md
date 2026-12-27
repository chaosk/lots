# Tasks: In-person play

- [X] T001 Add `sessions.in_person` in migrations/20270103090000_in_person and src/schema.rs
- [X] T002 Add `Session.in_person` and `Board.in_person`, and refuse votes and talk, in core/src/session/mod.rs and core/src/view/board.rs
- [X] T003 Add `NewSession.in_person` and `SessionSummary.in_person` in types/src/sessions.rs
- [X] T004 [US1] Create, enter and list in-person sessions in src/sessions/mod.rs and src/sessions/store.rs, without voice in src/sessions/live.rs
- [X] T005 [US2] Keep them out of every countdown in src/sessions/sweep.rs, src/sessions/store.rs and src/sessions/live.rs
- [X] T006 [US1] Server tests in tests/in_person.rs
- [X] T007 [US1] Front page choice and ticket in app/src/pages/home.rs, app/src/api.rs and app/style/main.css
- [X] T008 [US1] Hide the remote parts of the board in app/src/board/{about,actions,desk,mod,trays}.rs
- [X] T009 [US1] Browser test in e2e/tests/in-person.spec.ts
