-- What of an entity makes one of its bars move faster or slower, each way on its own.
ALTER TABLE property ADD COLUMN pacing jsonb NOT NULL DEFAULT '{}';
