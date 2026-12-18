-- Storytellers can also write among themselves. Nobody else reads that channel.
ALTER TABLE messages DROP CONSTRAINT messages_channel_check;
ALTER TABLE messages ADD CONSTRAINT messages_channel_check
    CHECK (channel IN ('everyone', 'spectators', 'storytellers', 'direct', 'tellers'));
