-- What an equipment record's byte 1 and its 16 bits at +4 mean depends on the kind, so the names `deco_count` and
-- `deco_level` (the first reading, true of a talisman only) are replaced by names that say both: the game's code
-- (mhtri-decomp, 2026-12-09) has byte 1 as an armour piece's upgrade level minus one, a bowgun frame's gun level or a
-- talisman's decoration slots, and the 16 bits as a dye colour (RGB565) or a talisman's skill points. Nothing else
-- changes: the values stay as they were stored. SQLite rewrites the names in the CHECK constraints too.
ALTER TABLE hunter_equipment RENAME COLUMN deco_count TO level_or_slots;
ALTER TABLE hunter_equipment RENAME COLUMN deco_level TO colour_or_points;
