-- A new app that waits for its first code, while the old one keeps counting.
ALTER TABLE authenticators ADD COLUMN next_sealed TEXT;
