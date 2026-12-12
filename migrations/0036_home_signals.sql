-- How a video became watched: playback, manual, bulk or plex. NULL while
-- unwatched and for watches recorded before this column existed.
ALTER TABLE videos ADD COLUMN watched_via TEXT;

-- Home visits: a new one after 30 minutes without a home view.
CREATE TABLE IF NOT EXISTS home_visits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL
);

-- The home cards seen in a visit, once per YouTube video per visit.
CREATE TABLE IF NOT EXISTS home_impressions (
    visit_id INTEGER NOT NULL,
    youtube_id TEXT NOT NULL,
    video_id TEXT NOT NULL,
    row_kind TEXT NOT NULL,
    category_id TEXT,
    position INTEGER NOT NULL,
    seen_at TEXT NOT NULL,
    UNIQUE (visit_id, youtube_id)
);
CREATE INDEX IF NOT EXISTS idx_home_impressions_seen_at ON home_impressions (seen_at);

-- Plays: where each started and how far it got.
CREATE TABLE IF NOT EXISTS video_plays (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    video_id TEXT NOT NULL,
    youtube_id TEXT NOT NULL,
    started_at TEXT NOT NULL,
    origin TEXT NOT NULL,
    visit_id INTEGER,
    row_kind TEXT,
    category_id TEXT,
    position INTEGER,
    furthest_position_seconds INTEGER NOT NULL DEFAULT 0,
    became_watched INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_video_plays_started_at ON video_plays (started_at);
CREATE INDEX IF NOT EXISTS idx_video_plays_visit ON video_plays (visit_id);
