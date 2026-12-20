UPDATE sessions
SET format_version = 3,
    state = (state::jsonb || jsonb_build_object('messages', night_messages::jsonb))::text
WHERE format_version = 4;
ALTER TABLE sessions DROP COLUMN night_messages;
