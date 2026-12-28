-- One pass is one save of the whole world: its parts are written together or not at all.
CREATE TABLE backup (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    pass bigint NOT NULL,
    at bigint NOT NULL,
    -- Null for what belongs to the whole world.
    region_id integer,
    file text NOT NULL,
    digest text NOT NULL,
    UNIQUE NULLS NOT DISTINCT (pass, region_id)
);
