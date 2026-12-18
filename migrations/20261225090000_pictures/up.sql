-- A person's own picture, shown in their square while their camera is off.
CREATE TABLE pictures (
    account_id uuid PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('image/png', 'image/jpeg', 'image/webp')),
    bytes bytea NOT NULL CHECK (octet_length(bytes) BETWEEN 1 AND 262144),
    changed_at timestamptz NOT NULL DEFAULT now()
);
