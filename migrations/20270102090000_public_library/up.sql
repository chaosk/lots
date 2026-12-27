-- Files an admin has made public, which every member with a library can play
-- with. Only their owner changes them.
ALTER TABLE library ADD COLUMN public boolean NOT NULL DEFAULT false;
CREATE INDEX library_public ON library (added_at DESC) WHERE public;
