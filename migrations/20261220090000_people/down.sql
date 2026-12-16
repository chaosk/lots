ALTER TABLE email_links DROP COLUMN return_page;
DROP TABLE vote_settings;
DROP TABLE spectator_messages;
DROP TABLE room_members;

-- Only the owner stays.
UPDATE rooms
SET format_version = 2,
    state = (state::jsonb -> 'game' || jsonb_build_object(
        'parts', jsonb_build_object(owner_id, jsonb_build_object('type', 'storyteller'))
    ))::text
WHERE format_version = 3;
