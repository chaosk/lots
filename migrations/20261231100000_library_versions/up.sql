-- A file can be replaced by a new version, and fetched from a link again.
ALTER TABLE library ADD COLUMN updated_at timestamptz, ADD COLUMN link text;
