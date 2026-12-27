-- Sessions for a game at a table, which only their storyteller uses. They are
-- kept until deleted, so no countdown runs for them.
ALTER TABLE sessions ADD COLUMN in_person boolean NOT NULL DEFAULT false;
