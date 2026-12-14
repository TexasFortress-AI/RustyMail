-- Whether a follow-up and its Todo Tooling card were both done when they were last
-- compared, so a tick made on one side can be told from a tick made on the other.
-- NULL: the entry has no card yet.
ALTER TABLE follow_ups ADD COLUMN todo_done INTEGER;
