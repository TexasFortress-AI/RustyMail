-- What the owner types about a task beyond its title and dates.
ALTER TABLE follow_ups ADD COLUMN notes TEXT;      -- the description, in the owner's words
-- JSON of what Todo Tooling is told when the card is made: planned_on, flagged,
-- energy, estimate_minutes, tags, gain. NULL when none was set.
ALTER TABLE follow_ups ADD COLUMN qualities TEXT;
