UPDATE email_links SET return_page = '/rooms/' || substr(return_page, 11) WHERE return_page LIKE '/sessions/%';
ALTER TABLE spectator_messages RENAME CONSTRAINT spectator_messages_session_id_fkey TO spectator_messages_room_id_fkey;
ALTER INDEX spectator_messages_session RENAME TO spectator_messages_room;
ALTER TABLE spectator_messages RENAME COLUMN session_id TO room_id;
ALTER TABLE session_members RENAME CONSTRAINT session_members_account_id_fkey TO room_members_account_id_fkey;
ALTER TABLE session_members RENAME CONSTRAINT session_members_session_id_fkey TO room_members_room_id_fkey;
ALTER TABLE session_members RENAME CONSTRAINT session_members_part_check TO room_members_part_check;
ALTER INDEX session_members_account RENAME TO room_members_account;
ALTER INDEX session_members_pkey RENAME TO room_members_pkey;
ALTER TABLE session_members RENAME COLUMN session_id TO room_id;
ALTER TABLE session_members RENAME TO room_members;
ALTER TABLE sessions RENAME CONSTRAINT sessions_script_hash_fkey TO rooms_script_hash_fkey;
ALTER TABLE sessions RENAME CONSTRAINT sessions_pack_hash_fkey TO rooms_pack_hash_fkey;
ALTER TABLE sessions RENAME CONSTRAINT sessions_owner_id_fkey TO rooms_owner_id_fkey;
ALTER TABLE sessions RENAME CONSTRAINT sessions_code_check TO rooms_code_check;
ALTER TABLE sessions RENAME CONSTRAINT sessions_check TO rooms_check;
ALTER INDEX sessions_gone RENAME TO rooms_gone;
ALTER INDEX sessions_script RENAME TO rooms_script;
ALTER INDEX sessions_pack RENAME TO rooms_pack;
ALTER INDEX sessions_owner RENAME TO rooms_owner;
ALTER INDEX sessions_code_key RENAME TO rooms_code_key;
ALTER INDEX sessions_pkey RENAME TO rooms_pkey;
ALTER TABLE sessions RENAME TO rooms;
ALTER TABLE devices RENAME CONSTRAINT devices_account_id_fkey TO sessions_account_id_fkey;
ALTER INDEX devices_account RENAME TO sessions_account;
ALTER INDEX devices_code_hash_key RENAME TO sessions_code_hash_key;
ALTER INDEX devices_pkey RENAME TO sessions_pkey;
ALTER TABLE devices RENAME COLUMN name TO device;
ALTER TABLE devices RENAME TO sessions;

DROP TRIGGER device_signed_out ON sessions;
DROP FUNCTION tell_device_signed_out;
CREATE FUNCTION tell_session_ended() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('lots_session_ended', OLD.id::text);
    RETURN NULL;
END
$$;
CREATE TRIGGER session_ended AFTER DELETE ON sessions
    FOR EACH ROW EXECUTE FUNCTION tell_session_ended();
