-- Whether a link reads a bar by whole levels or little by little.
ALTER TABLE link ADD COLUMN response text NOT NULL DEFAULT 'steps';
