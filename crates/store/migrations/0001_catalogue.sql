CREATE TABLE profile_type (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE
);

CREATE TABLE profile_family (
    id bigint PRIMARY KEY,
    type_id bigint NOT NULL REFERENCES profile_type,
    name text NOT NULL UNIQUE
);

CREATE TABLE property (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE,
    kind text NOT NULL,
    carried_by text NOT NULL,
    default_min bigint NOT NULL,
    default_max bigint NOT NULL,
    default_speed bigint NOT NULL,
    reference bigint NOT NULL
);

CREATE TABLE tag (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE
);

CREATE TABLE profile (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE,
    type_id bigint NOT NULL REFERENCES profile_type,
    family_id bigint REFERENCES profile_family,
    -- Checked at the end of the import: a child may be written before its parent.
    parent_id bigint REFERENCES profile DEFERRABLE INITIALLY DEFERRED,
    "values" jsonb NOT NULL
);

CREATE TABLE profile_tag (
    profile_id bigint NOT NULL REFERENCES profile,
    tag_id bigint NOT NULL REFERENCES tag,
    gesture text NOT NULL,
    visibility text NOT NULL,
    PRIMARY KEY (profile_id, tag_id)
);
