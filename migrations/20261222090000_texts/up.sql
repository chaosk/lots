-- Not only spectators write now. Each message belongs to a channel: everyone,
-- spectators, storytellers (one player and all storytellers) or direct (two
-- players beside each other).
ALTER TABLE spectator_messages RENAME TO messages;
ALTER INDEX spectator_messages_pkey RENAME TO messages_pkey;
ALTER INDEX spectator_messages_session RENAME TO messages_session;
ALTER INDEX spectator_messages_account RENAME TO messages_account;
ALTER TABLE messages RENAME CONSTRAINT spectator_messages_account_id_fkey TO messages_account_id_fkey;
ALTER TABLE messages RENAME CONSTRAINT spectator_messages_session_id_fkey TO messages_session_id_fkey;
ALTER TABLE messages RENAME CONSTRAINT spectator_messages_body_check TO messages_body_check;
ALTER TABLE messages
    ADD COLUMN channel text NOT NULL DEFAULT 'spectators'
        CHECK (channel IN ('everyone', 'spectators', 'storytellers', 'direct')),
    -- The player who talks with storytellers, or who a direct message is for.
    ADD COLUMN with_id uuid REFERENCES accounts ON DELETE CASCADE,
    ADD CONSTRAINT messages_with_check
        CHECK ((with_id IS NOT NULL) = (channel IN ('storytellers', 'direct')));
ALTER TABLE messages ALTER COLUMN channel DROP DEFAULT;
CREATE INDEX messages_with ON messages (with_id);
