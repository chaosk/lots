UPDATE sessions
SET format_version = 5,
    state = jsonb_set(state::jsonb, '{game}', (state::jsonb -> 'game') || votes::jsonb)::text
WHERE format_version = 6;
ALTER TABLE sessions DROP COLUMN votes;
