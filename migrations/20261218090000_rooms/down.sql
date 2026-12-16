DROP TABLE last_choices;
DROP TABLE rooms;

CREATE TABLE games (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    pack_hash bytea NOT NULL REFERENCES content,
    script_hash bytea NOT NULL REFERENCES content,
    name text NOT NULL,
    created_at timestamptz NOT NULL,
    version bigint NOT NULL,
    format_version integer NOT NULL,
    state text NOT NULL,
    recent_commands uuid[] NOT NULL,
    storyteller_gone_since timestamptz
);
CREATE INDEX games_owner ON games (owner_id);
CREATE INDEX games_pack ON games (pack_hash);
CREATE INDEX games_script ON games (script_hash);
CREATE INDEX games_gone ON games (storyteller_gone_since);
