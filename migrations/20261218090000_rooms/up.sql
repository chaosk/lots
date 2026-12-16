-- Games are played in rooms, which have a code and may not have files yet. No
-- game is kept for long, so none are carried over.
DROP TABLE games;

-- One row per room with the game in it, replaced after every change.
CREATE TABLE rooms (
    id uuid PRIMARY KEY,
    -- The address. Written in one way only, so that it can be compared.
    code text NOT NULL UNIQUE
        CHECK (code ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(code) BETWEEN 4 AND 40),
    owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    -- Null until files are chosen.
    pack_hash bytea REFERENCES content,
    script_hash bytea REFERENCES content,
    script_name text,
    created_at timestamptz NOT NULL,
    version bigint NOT NULL,
    format_version integer NOT NULL,
    -- JSON, read only as a whole.
    state text NOT NULL,
    recent_commands uuid[] NOT NULL,
    -- Null while a storyteller is connected.
    storyteller_gone_since timestamptz,
    CHECK (num_nulls(pack_hash, script_hash, script_name) IN (0, 3))
);
CREATE INDEX rooms_owner ON rooms (owner_id);
CREATE INDEX rooms_pack ON rooms (pack_hash);
CREATE INDEX rooms_script ON rooms (script_hash);
CREATE INDEX rooms_gone ON rooms (storyteller_gone_since);

-- The files each person chose last, for their next room.
CREATE TABLE last_choices (
    owner_id uuid PRIMARY KEY REFERENCES accounts ON DELETE CASCADE,
    pack_id uuid NOT NULL REFERENCES library ON DELETE CASCADE,
    script_id uuid NOT NULL REFERENCES library ON DELETE CASCADE
);
CREATE INDEX last_choices_pack ON last_choices (pack_id);
CREATE INDEX last_choices_script ON last_choices (script_id);
