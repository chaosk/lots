ALTER TABLE messages DROP CONSTRAINT messages_channel_check;
ALTER TABLE messages DROP CONSTRAINT messages_with_check;

UPDATE messages SET channel = 'storytellers' WHERE channel = 'to_player';
UPDATE messages SET channel = 'storytellers', with_id = account_id
WHERE channel = 'to_storyteller';
-- One for all storytellers again.
DELETE FROM messages AS copy USING messages AS first
WHERE copy.channel = 'between_storytellers' AND first.channel = 'between_storytellers'
  AND copy.session_id = first.session_id AND copy.account_id = first.account_id
  AND copy.body = first.body AND copy.sent_at = first.sent_at AND copy.id > first.id;
UPDATE messages SET channel = 'tellers', with_id = NULL WHERE channel = 'between_storytellers';

ALTER TABLE messages ADD CONSTRAINT messages_channel_check
    CHECK (channel IN ('everyone', 'spectators', 'storytellers', 'direct', 'tellers'));
ALTER TABLE messages ADD CONSTRAINT messages_with_check
    CHECK ((with_id IS NOT NULL) = (channel IN ('storytellers', 'direct')));
