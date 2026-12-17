ALTER TABLE accounts ADD COLUMN pronouns text CHECK (char_length(pronouns) BETWEEN 1 AND 30);
