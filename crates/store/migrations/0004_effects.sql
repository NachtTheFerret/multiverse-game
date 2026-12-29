CREATE TABLE effect (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE,
    exclusive_family text,
    strength integer NOT NULL,
    -- Seconds of game time; null for an effect that lasts as long as it is carried.
    duration bigint,
    tag_mode text NOT NULL,
    modifiers jsonb NOT NULL
);

CREATE TABLE effect_tag (
    effect_id bigint NOT NULL REFERENCES effect,
    tag_id bigint NOT NULL REFERENCES tag,
    PRIMARY KEY (effect_id, tag_id)
);

CREATE TABLE profile_effect (
    profile_id bigint NOT NULL REFERENCES profile,
    effect_id bigint NOT NULL REFERENCES effect,
    PRIMARY KEY (profile_id, effect_id)
);
