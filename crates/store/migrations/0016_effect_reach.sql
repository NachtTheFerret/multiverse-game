-- Whom an effect reaches: what has it, those in it, or those who live in it.
ALTER TABLE effect ADD COLUMN reach text NOT NULL DEFAULT 'self';
