CREATE TABLE link (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE,
    intensity_property_id bigint NOT NULL REFERENCES property,
    sensitivity_property_id bigint REFERENCES property,
    changed_property_id bigint NOT NULL REFERENCES property,
    coefficient bigint NOT NULL,
    scope text NOT NULL,
    replaces_copy boolean NOT NULL
);

-- The settings of the whole world: one row at most.
CREATE TABLE world_rules (
    one boolean PRIMARY KEY DEFAULT true CHECK (one),
    rules jsonb NOT NULL
);
