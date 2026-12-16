-- A room keeps its people around the game. Until now there was only the owner,
-- who was its one storyteller.
UPDATE rooms
SET format_version = 3,
    state = jsonb_build_object(
        'owner', owner_id,
        'people', jsonb_build_object(owner_id, jsonb_build_object(
            'part', jsonb_build_object('type', 'storyteller'),
            'since', floor(extract(epoch FROM created_at) * 1000)::bigint
        )),
        'locked', false,
        'removed', '[]'::jsonb,
        'invited', '[]'::jsonb,
        'boardAccess', '{}'::jsonb,
        'seenBoard', '[]'::jsonb,
        'screens', '[]'::jsonb,
        'sent', false,
        'number', 1,
        'game', state::jsonb - 'parts'
    )::text
WHERE format_version = 2;

-- Who is in which room, as its state says too. This finds someone's rooms.
CREATE TABLE room_members (
    room_id uuid NOT NULL REFERENCES rooms ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    part text NOT NULL CHECK (part IN ('storyteller', 'player', 'spectator')),
    PRIMARY KEY (room_id, account_id)
);
CREATE INDEX room_members_account ON room_members (account_id);
INSERT INTO room_members SELECT id, owner_id, 'storyteller' FROM rooms;

-- What spectators and storytellers write to each other.
CREATE TABLE spectator_messages (
    id uuid PRIMARY KEY,
    room_id uuid NOT NULL REFERENCES rooms ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    body text NOT NULL CHECK (length(body) BETWEEN 1 AND 500),
    sent_at timestamptz NOT NULL
);
CREATE INDEX spectator_messages_room ON spectator_messages (room_id, sent_at);
CREATE INDEX spectator_messages_account ON spectator_messages (account_id);

-- How someone likes the votes they run.
CREATE TABLE vote_settings (
    account_id uuid PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    per_seat_ms integer NOT NULL CHECK (per_seat_ms BETWEEN 500 AND 3000),
    countdown boolean NOT NULL
);

-- Where in LOTS to go after signing in by email.
ALTER TABLE email_links ADD COLUMN return_page text NOT NULL DEFAULT '/';
