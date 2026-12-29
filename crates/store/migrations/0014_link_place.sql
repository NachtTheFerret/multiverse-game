-- The number of a place that scales the push between those who are there.
ALTER TABLE link ADD COLUMN place_property_id bigint REFERENCES property;
