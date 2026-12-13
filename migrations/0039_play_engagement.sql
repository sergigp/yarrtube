-- Seconds of the video actually played during the play, seeks excluded.
ALTER TABLE video_plays ADD COLUMN played_seconds INTEGER NOT NULL DEFAULT 0;
-- When the play first played half its video's known duration or 8 minutes.
ALTER TABLE video_plays RENAME COLUMN half_watched_at TO engaged_at;
-- Set by the furthest-position rule, which resumed plays satisfied at once.
UPDATE video_plays SET engaged_at = NULL;
-- The latest play of a YouTube video, to recognise a rewatch picked up again.
CREATE INDEX IF NOT EXISTS idx_video_plays_youtube_id ON video_plays (youtube_id, started_at);
