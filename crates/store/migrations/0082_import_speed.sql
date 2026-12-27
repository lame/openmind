-- So that an import of millions of rows never looks at all of them at once.
ALTER TABLE imports ADD COLUMN counts_json TEXT; -- list of Count, as of when it last came to rest
DROP INDEX import_rows_who; -- it had the visits of long ago too, which nobody looks up
CREATE INDEX import_rows_who ON import_rows (import_id, part, who)
  WHERE who IS NOT NULL AND part NOT IN ('past_visits', 'past_sales');
CREATE INDEX import_rows_troubled ON import_rows (import_id, part, outside_id) WHERE troubles_json <> '[]';
CREATE INDEX import_rows_round ON import_rows (import_id, part, round);
-- One that is at rest is counted now, because nothing else counts it before its next work.
UPDATE imports SET counts_json = (
  SELECT json_group_array(json_object('part', part, 'verdict', verdict, 'rows', n, 'troubled', troubled))
  FROM (
    SELECT part, verdict, count(*) AS n, sum(troubles_json <> '[]') AS troubled FROM import_rows
    WHERE import_id = imports.import_id GROUP BY part, verdict
    UNION ALL SELECT 'past_visits', 'same', count(*), 0 FROM past_visits
    WHERE import_id = imports.import_id HAVING count(*) > 0
    UNION ALL SELECT 'past_sales', 'same', count(*), 0 FROM past_sales
    WHERE import_id = imports.import_id HAVING count(*) > 0))
WHERE step_json IS NULL;
