DROP INDEX sessions_held;
ALTER TABLE sessions DROP COLUMN held_until;
DROP TRIGGER picture_changed ON pictures;
DROP TRIGGER account_renamed ON accounts;
DROP FUNCTION tell_renamed;
