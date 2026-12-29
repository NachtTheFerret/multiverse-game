-- Whether two camps on a bar split a group.
ALTER TABLE property ADD COLUMN splits_groups boolean NOT NULL DEFAULT false;
