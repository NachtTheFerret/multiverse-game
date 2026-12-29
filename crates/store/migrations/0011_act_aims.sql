-- Whether an act is aimed at someone.
ALTER TABLE profile ADD COLUMN aims boolean NOT NULL DEFAULT false;
