-- Votes, hands up and what they show change with every raised hand and every
-- step of the pointer, so they are written apart from the rest of a session,
-- which then stays as it is. The state keeps empty lists in their place.
ALTER TABLE sessions ADD COLUMN votes text NOT NULL DEFAULT '{}';
UPDATE sessions
SET format_version = 6,
    votes = coalesce((
        SELECT jsonb_object_agg(key, value)
        FROM jsonb_each(state::jsonb -> 'game')
        WHERE key IN ('nominations', 'hands', 'signs', 'pointing')
    ), '{}'::jsonb)::text,
    state = jsonb_set(jsonb_set(
        state::jsonb #- '{game,signs}' #- '{game,pointing}',
        '{game,nominations}', '[]'), '{game,hands}', '[]')::text
WHERE format_version = 5;
