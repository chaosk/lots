-- Night messages are most of a session by the end of a game, but change only at
-- night, so they are written apart from the rest, when they change.
ALTER TABLE sessions ADD COLUMN night_messages text NOT NULL DEFAULT '[]';
UPDATE sessions
SET format_version = 4,
    night_messages = coalesce(state::jsonb -> 'messages', '[]'::jsonb)::text,
    state = (state::jsonb - 'messages')::text
WHERE format_version = 3;
