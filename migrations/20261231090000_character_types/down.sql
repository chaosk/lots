CREATE TEMPORARY TABLE renamed ON COMMIT DROP AS
SELECT hash AS old, sha256(convert_to(text, 'UTF8')) AS new, text
FROM (
    SELECT hash, regexp_replace(regexp_replace(regexp_replace(body,
        '"formatVersion"(\s*:\s*)2(?![0-9.eE])', '"formatVersion"\11'),
        '"characterTypes"(\s*:)', '"teams"\1', 'g'),
        '"characterType"(\s*:)', '"team"\1', 'g') AS text
    FROM content
    WHERE kind = 'pack' AND body ~ '"formatVersion"\s*:\s*2(?![0-9.eE])'
) AS packs;

INSERT INTO content (hash, kind, body)
SELECT new, 'pack', text FROM renamed
ON CONFLICT DO NOTHING;
UPDATE library SET content_hash = new FROM renamed WHERE content_hash = old;
UPDATE sessions SET pack_hash = new FROM renamed WHERE pack_hash = old;
DELETE FROM content USING renamed WHERE hash = old;

UPDATE sessions
SET state = regexp_replace(state, '"characterType"(\s*:)', '"team"\1', 'g'), format_version = 4
WHERE format_version = 5;
