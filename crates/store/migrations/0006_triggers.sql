CREATE TABLE trigger (
    id bigint PRIMARY KEY,
    name text NOT NULL UNIQUE,
    conditions jsonb NOT NULL,
    chance integer NOT NULL,
    cooldown bigint NOT NULL
);

ALTER TABLE effect ADD COLUMN actions jsonb NOT NULL DEFAULT '[]';
ALTER TABLE profile ADD COLUMN trigger_id bigint REFERENCES trigger;
