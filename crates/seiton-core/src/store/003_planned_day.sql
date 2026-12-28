-- For tasks planned for a whole day instead of an exact time.
ALTER TABLE tasks ADD COLUMN planned_day TEXT;
CREATE INDEX tasks_planned_day ON tasks (planned_day);

-- As old as the planned time, so that this never replaces a day chosen on
-- another device.
INSERT INTO fields (kind, item_id, name, value, stamp, device)
SELECT kind, item_id, 'planned_day', 'null', stamp, device
FROM fields WHERE kind = 'task' AND name = 'planned_at';
