-- Rules packs and saved games call them characters now, not roles. The names
-- are replaced only where they are fields: inside a text, the closing quote
-- would have a backslash before it.
CREATE TEMPORARY TABLE renamed ON COMMIT DROP AS
SELECT hash AS old, sha256(convert_to(text, 'UTF8')) AS new, text
FROM (
    SELECT hash, regexp_replace(body, '"roles"(\s*:)', '"characters"\1', 'g') AS text
    FROM content
    WHERE kind = 'pack' AND body ~ '"roles"\s*:'
) AS packs;

-- A file is found by the hash of its text, so it needs a new one.
INSERT INTO content (hash, kind, body)
SELECT new, 'pack', text FROM renamed
ON CONFLICT DO NOTHING;
UPDATE library SET content_hash = new FROM renamed WHERE content_hash = old;
UPDATE rooms SET pack_hash = new FROM renamed WHERE pack_hash = old;
DELETE FROM content USING renamed WHERE hash = old;

UPDATE rooms
SET state = regexp_replace(state, '"role"(\s*:)', '"character"\1', 'g'), format_version = 2
WHERE format_version = 1;
