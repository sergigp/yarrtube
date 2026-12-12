ALTER TABLE videos ADD COLUMN tagging_status TEXT NOT NULL DEFAULT 'PENDING';
ALTER TABLE videos ADD COLUMN tagging_failed_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE videos ADD COLUMN tagging_last_failed_at TEXT;
-- A video's AI tags, at most one row per video; mood NULL when the model was unsure.
CREATE TABLE IF NOT EXISTS video_tags (
    video_id TEXT PRIMARY KEY,
    mood TEXT,
    decided_by TEXT NOT NULL,
    model TEXT NOT NULL,
    tagged_at TEXT NOT NULL
);
-- Its topics, in the model's order.
CREATE TABLE IF NOT EXISTS video_topics (
    video_id TEXT NOT NULL,
    topic TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (video_id, topic)
);
CREATE INDEX IF NOT EXISTS idx_video_topics_topic ON video_topics (topic);
-- Tags go with their video.
CREATE TRIGGER IF NOT EXISTS delete_video_tags AFTER DELETE ON videos
BEGIN
    DELETE FROM video_tags WHERE video_id = OLD.id;
    DELETE FROM video_topics WHERE video_id = OLD.id;
END;
