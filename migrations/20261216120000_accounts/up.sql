CREATE TABLE accounts (
    id uuid PRIMARY KEY,
    display_name text CHECK (char_length(display_name) BETWEEN 1 AND 40),
    status text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'blocked')),
    admin boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL
);

CREATE TABLE sign_in_methods (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('discord', 'email')),
    identifier text NOT NULL,
    added_at timestamptz NOT NULL,
    UNIQUE (kind, identifier)
);
CREATE INDEX sign_in_methods_account ON sign_in_methods (account_id);

-- Codes are stored only as SHA-256 hashes.
CREATE TABLE sessions (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    code_hash bytea NOT NULL UNIQUE,
    signed_in_at timestamptz NOT NULL,
    last_used_at timestamptz NOT NULL,
    device text NOT NULL
);
CREATE INDEX sessions_account ON sessions (account_id);

CREATE TABLE email_links (
    id uuid PRIMARY KEY,
    address text NOT NULL,
    code_hash bytea NOT NULL UNIQUE,
    purpose text NOT NULL CHECK (purpose IN ('sign_in', 'link')),
    account_id uuid REFERENCES accounts ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    used_at timestamptz,
    CHECK ((purpose = 'sign_in') = (account_id IS NULL))
);
CREATE INDEX email_links_address ON email_links (address);
CREATE INDEX email_links_account ON email_links (account_id);

CREATE TABLE discord_attempts (
    id uuid PRIMARY KEY,
    code_hash bytea NOT NULL UNIQUE,
    purpose text NOT NULL CHECK (purpose IN ('sign_in', 'link')),
    account_id uuid REFERENCES accounts ON DELETE CASCADE,
    return_page text NOT NULL,
    expires_at timestamptz NOT NULL,
    CHECK ((purpose = 'sign_in') = (account_id IS NULL))
);
CREATE INDEX discord_attempts_account ON discord_attempts (account_id);

CREATE TABLE request_counts (
    key text NOT NULL,
    window_start timestamptz NOT NULL,
    count integer NOT NULL,
    PRIMARY KEY (key, window_start)
);

-- One row, always.
CREATE TABLE server_settings (
    id integer PRIMARY KEY CHECK (id = 1),
    sign_ups_open boolean NOT NULL
);
INSERT INTO server_settings VALUES (1, true);
