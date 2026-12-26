-- So that an import of millions of rows never looks at all of them at once.
ALTER TABLE imports ADD COLUMN counts_json TEXT; -- list of Count, as of when it last came to rest
DROP INDEX import_rows_who; -- it had the visits of long ago too, which nobody looks up
CREATE INDEX import_rows_who ON import_rows (import_id, part, who)
  WHERE who IS NOT NULL AND part NOT IN ('past_visits', 'past_sales');
CREATE INDEX import_rows_troubled ON import_rows (import_id, part, outside_id) WHERE troubles_json <> '[]';
CREATE INDEX import_rows_unsaid ON import_rows (import_id, part) WHERE verdict = 'problem' AND troubles_json = '[]';
