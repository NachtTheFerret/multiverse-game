-- The places born inside whoever is born from a profile.
ALTER TABLE profile ADD COLUMN rooms jsonb NOT NULL DEFAULT '[]';
