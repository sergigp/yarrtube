-- When a play first reached half its video's known duration or made it
-- watched; NULL until then and for plays recorded before this column.
ALTER TABLE video_plays ADD COLUMN half_watched_at TEXT;
-- Whether the video was already watched when the play started.
ALTER TABLE video_plays ADD COLUMN rewatch INTEGER NOT NULL DEFAULT 0;
