-- A room is now called a session. That was the word for where someone is
-- signed in, which is now a device.
ALTER TABLE sessions RENAME TO devices;
ALTER TABLE devices RENAME COLUMN device TO name;
ALTER INDEX sessions_pkey RENAME TO devices_pkey;
ALTER INDEX sessions_code_hash_key RENAME TO devices_code_hash_key;
ALTER INDEX sessions_account RENAME TO devices_account;
ALTER TABLE devices RENAME CONSTRAINT sessions_account_id_fkey TO devices_account_id_fkey;

-- Tells every server when a device is signed out, however that happened.
DROP TRIGGER session_ended ON devices;
DROP FUNCTION tell_session_ended;
CREATE FUNCTION tell_device_signed_out() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('lots_device_signed_out', OLD.id::text);
    RETURN NULL;
END $$;
CREATE TRIGGER device_signed_out AFTER DELETE ON devices
    FOR EACH ROW EXECUTE FUNCTION tell_device_signed_out();

ALTER TABLE rooms RENAME TO sessions;
ALTER INDEX rooms_pkey RENAME TO sessions_pkey;
ALTER INDEX rooms_code_key RENAME TO sessions_code_key;
ALTER INDEX rooms_owner RENAME TO sessions_owner;
ALTER INDEX rooms_pack RENAME TO sessions_pack;
ALTER INDEX rooms_script RENAME TO sessions_script;
ALTER INDEX rooms_gone RENAME TO sessions_gone;
ALTER TABLE sessions RENAME CONSTRAINT rooms_check TO sessions_check;
ALTER TABLE sessions RENAME CONSTRAINT rooms_code_check TO sessions_code_check;
ALTER TABLE sessions RENAME CONSTRAINT rooms_owner_id_fkey TO sessions_owner_id_fkey;
ALTER TABLE sessions RENAME CONSTRAINT rooms_pack_hash_fkey TO sessions_pack_hash_fkey;
ALTER TABLE sessions RENAME CONSTRAINT rooms_script_hash_fkey TO sessions_script_hash_fkey;

ALTER TABLE room_members RENAME TO session_members;
ALTER TABLE session_members RENAME COLUMN room_id TO session_id;
ALTER INDEX room_members_pkey RENAME TO session_members_pkey;
ALTER INDEX room_members_account RENAME TO session_members_account;
ALTER TABLE session_members RENAME CONSTRAINT room_members_part_check TO session_members_part_check;
ALTER TABLE session_members RENAME CONSTRAINT room_members_room_id_fkey TO session_members_session_id_fkey;
ALTER TABLE session_members RENAME CONSTRAINT room_members_account_id_fkey TO session_members_account_id_fkey;

ALTER TABLE spectator_messages RENAME COLUMN room_id TO session_id;
ALTER INDEX spectator_messages_room RENAME TO spectator_messages_session;
ALTER TABLE spectator_messages RENAME CONSTRAINT spectator_messages_room_id_fkey TO spectator_messages_session_id_fkey;

-- Where someone goes after signing in by email.
UPDATE email_links SET return_page = '/sessions/' || substr(return_page, 8) WHERE return_page LIKE '/rooms/%';
