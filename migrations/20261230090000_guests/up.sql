-- Someone who only gave a name. Nothing but their one device leads back to them,
-- so they can't look after the server, and go once that device is signed out.
ALTER TABLE accounts ADD COLUMN guest boolean NOT NULL DEFAULT false;
ALTER TABLE accounts ADD CONSTRAINT accounts_guest_check CHECK (NOT (guest AND admin));
