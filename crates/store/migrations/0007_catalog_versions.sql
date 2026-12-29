-- Every set of settings a world has run under, each kept whole.
CREATE TABLE catalog_version (
    version bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- The moment of the world it took effect at.
    world_time bigint NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now(),
    settings jsonb NOT NULL,
    changes jsonb NOT NULL
);

-- The settings each save was made under; null for a save older than this table.
ALTER TABLE backup ADD COLUMN catalog_version bigint REFERENCES catalog_version;
