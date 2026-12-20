-- What a player and the storytellers write to each other, and storytellers among
-- themselves, is now always between two people, and nobody else reads it.
ALTER TABLE messages DROP CONSTRAINT messages_channel_check;
ALTER TABLE messages DROP CONSTRAINT messages_with_check;

-- A storyteller to a player stays with that player.
UPDATE messages SET channel = 'to_player'
WHERE channel = 'storytellers' AND account_id <> with_id;

-- A player wrote to all storytellers. It goes to the one who last answered them,
-- or to the one the session belongs to.
UPDATE messages AS asked SET channel = 'to_storyteller', with_id = coalesce(
    (SELECT answer.account_id FROM messages AS answer
      WHERE answer.session_id = asked.session_id AND answer.channel = 'to_player'
        AND answer.with_id = asked.account_id
      ORDER BY answer.sent_at DESC LIMIT 1),
    (SELECT owner_id FROM sessions WHERE sessions.id = asked.session_id))
WHERE channel = 'storytellers';

-- Storytellers wrote to each other at once. Each of the others keeps a copy.
INSERT INTO messages (id, session_id, account_id, body, sent_at, channel, with_id)
SELECT gen_random_uuid(), sent.session_id, sent.account_id, sent.body, sent.sent_at,
       'between_storytellers', member.account_id
FROM messages AS sent
JOIN session_members AS member
  ON member.session_id = sent.session_id AND member.part = 'storyteller'
 AND member.account_id <> sent.account_id
WHERE sent.channel = 'tellers';
DELETE FROM messages WHERE channel = 'tellers';

ALTER TABLE messages ADD CONSTRAINT messages_channel_check CHECK (channel IN (
    'everyone', 'spectators', 'direct', 'to_player', 'to_storyteller', 'between_storytellers'));
ALTER TABLE messages ADD CONSTRAINT messages_with_check CHECK ((with_id IS NOT NULL) = (channel IN (
    'direct', 'to_player', 'to_storyteller', 'between_storytellers')));
