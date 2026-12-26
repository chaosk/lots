-- Rules packs call them character types now, not teams, from format version 2.
-- The names are replaced only where they are fields: inside a text, the closing
-- quote would have a backslash before it. Scripts keep "team", as other tools
-- write them.
CREATE TEMPORARY TABLE renamed ON COMMIT DROP AS
SELECT hash AS old, sha256(convert_to(text, 'UTF8')) AS new, text
FROM (
    SELECT hash, regexp_replace(regexp_replace(regexp_replace(body,
        '"formatVersion"(\s*:\s*)1(?![0-9.eE])', '"formatVersion"\12'),
        '"teams"(\s*:)', '"characterTypes"\1', 'g'),
        '"team"(\s*:)', '"characterType"\1', 'g') AS text
    FROM content
    WHERE kind = 'pack' AND body ~ '"formatVersion"\s*:\s*1(?![0-9.eE])'
) AS packs;

-- A file is found by the hash of its text, so it needs a new one.
INSERT INTO content (hash, kind, body)
SELECT new, 'pack', text FROM renamed
ON CONFLICT DO NOTHING;
UPDATE library SET content_hash = new FROM renamed WHERE content_hash = old;
UPDATE sessions SET pack_hash = new FROM renamed WHERE pack_hash = old;
DELETE FROM content USING renamed WHERE hash = old;

-- A pointing vote names the character type taking part.
UPDATE sessions
SET state = regexp_replace(state, '"team"(\s*:)', '"characterType"\1', 'g'), format_version = 5
WHERE format_version = 4;
