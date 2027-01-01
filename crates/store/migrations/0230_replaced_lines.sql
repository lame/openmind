-- Whoever takes a line away is asked which line it replaced. Without this, each answer read all lines, so a
-- restore of 10,000 lines took seconds and one of 100,000 minutes.
CREATE INDEX time_lines_replaces ON time_lines (replaces) WHERE replaces IS NOT NULL;
