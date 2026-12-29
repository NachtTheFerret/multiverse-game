-- Whether each fact of an act is kept for ever.
ALTER TABLE profile ADD COLUMN kept boolean NOT NULL DEFAULT false;
