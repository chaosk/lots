-- Where each file is among its owner's files of its kind, as they put them.
-- Those never moved, and new ones, are 0: first, newest first.
ALTER TABLE library ADD COLUMN position integer NOT NULL DEFAULT 0;
