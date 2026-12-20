-- Tells every server when someone has another name, other pronouns or another
-- picture, on whichever server that happened.
CREATE FUNCTION tell_renamed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_TABLE_NAME = 'accounts' THEN
        PERFORM pg_notify('lots_renamed', NEW.id::text);
    ELSIF TG_OP = 'DELETE' THEN
        PERFORM pg_notify('lots_renamed', OLD.account_id::text);
    ELSE
        PERFORM pg_notify('lots_renamed', NEW.account_id::text);
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER account_renamed AFTER UPDATE OF display_name, pronouns ON accounts
    FOR EACH ROW
    WHEN (OLD.display_name IS DISTINCT FROM NEW.display_name
          OR OLD.pronouns IS DISTINCT FROM NEW.pronouns)
    EXECUTE FUNCTION tell_renamed();
CREATE TRIGGER picture_changed AFTER INSERT OR UPDATE OR DELETE ON pictures
    FOR EACH ROW EXECUTE FUNCTION tell_renamed();

-- Until when the server that runs a session keeps it. A server that stops
-- without letting go leaves this behind, and the session's countdown starts.
ALTER TABLE sessions ADD COLUMN held_until timestamptz;
CREATE INDEX sessions_held ON sessions (held_until) WHERE storyteller_gone_since IS NULL;
