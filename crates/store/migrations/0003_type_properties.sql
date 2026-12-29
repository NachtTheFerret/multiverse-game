-- The properties that concern a profile type. Any other does not exist for its entities.
CREATE TABLE profile_type_property (
    type_id bigint NOT NULL REFERENCES profile_type,
    property_id bigint NOT NULL REFERENCES property,
    PRIMARY KEY (type_id, property_id)
);
