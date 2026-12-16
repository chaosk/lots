CREATE TEMPORARY TABLE renamed ON COMMIT DROP AS
SELECT hash AS old, sha256(convert_to(text, 'UTF8')) AS new, text
FROM (
    SELECT hash, regexp_replace(body, '"characters"(\s*:)', '"roles"\1', 'g') AS text
    FROM content
    WHERE kind = 'pack' AND body ~ '"characters"\s*:'
) AS packs;

INSERT INTO content (hash, kind, body)
SELECT new, 'pack', text FROM renamed
ON CONFLICT DO NOTHING;
UPDATE library SET content_hash = new FROM renamed WHERE content_hash = old;
UPDATE rooms SET pack_hash = new FROM renamed WHERE pack_hash = old;
DELETE FROM content USING renamed WHERE hash = old;

UPDATE rooms
SET state = regexp_replace(state, '"character"(\s*:)', '"role"\1', 'g'), format_version = 1
WHERE format_version = 2;
