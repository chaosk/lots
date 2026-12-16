-- The text of imported files. Each is kept once, under its SHA-256 hash, and
-- never changes.
CREATE TABLE content (
    hash bytea PRIMARY KEY CHECK (octet_length(hash) = 32),
    kind text NOT NULL CHECK (kind IN ('pack', 'script')),
    body text NOT NULL
);

-- Each person's rules packs and scripts.
CREATE TABLE library (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    content_hash bytea NOT NULL REFERENCES content,
    -- The pack a script was checked with. Packs have none.
    pack_id uuid REFERENCES library ON DELETE SET NULL,
    name text NOT NULL,
    added_at timestamptz NOT NULL,
    UNIQUE (owner_id, content_hash)
);
CREATE INDEX library_content ON library (content_hash);
CREATE INDEX library_pack ON library (pack_id);

-- One row per game, replaced after every change.
CREATE TABLE games (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    pack_hash bytea NOT NULL REFERENCES content,
    script_hash bytea NOT NULL REFERENCES content,
    name text NOT NULL,
    created_at timestamptz NOT NULL,
    version bigint NOT NULL,
    format_version integer NOT NULL,
    -- JSON, read only as a whole.
    state text NOT NULL,
    recent_commands uuid[] NOT NULL,
    -- Null while a storyteller is connected.
    storyteller_gone_since timestamptz
);
CREATE INDEX games_owner ON games (owner_id);
CREATE INDEX games_pack ON games (pack_hash);
CREATE INDEX games_script ON games (script_hash);
CREATE INDEX games_gone ON games (storyteller_gone_since);

-- Tells every server when a session ends, whatever ended it, so that its open
-- boards close.
CREATE FUNCTION tell_session_ended() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('lots_session_ended', OLD.id::text);
    RETURN NULL;
END
$$;
CREATE TRIGGER session_ended AFTER DELETE ON sessions
    FOR EACH ROW EXECUTE FUNCTION tell_session_ended();
