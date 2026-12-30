-- Whether a link reads where the pushed entity is rather than where it lives.
ALTER TABLE link ADD COLUMN here boolean NOT NULL DEFAULT false;
