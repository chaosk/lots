-- What someone chooses for themselves on the board, whatever their part: the
-- night order on tokens, the bluffs tray, and hotkeys. JSON, read by the app.
CREATE TABLE preferences (
    account_id uuid PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    chosen text NOT NULL CHECK (octet_length(chosen) BETWEEN 2 AND 16384)
);
