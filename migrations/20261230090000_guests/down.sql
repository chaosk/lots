-- Without the mark they would stay for good, though nobody could open them.
DELETE FROM accounts WHERE guest;
ALTER TABLE accounts DROP COLUMN guest;
