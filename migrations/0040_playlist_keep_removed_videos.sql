-- Whether a playlist keeps its downloaded videos once they leave the YouTube playlist.
ALTER TABLE playlists ADD COLUMN keep_removed_videos INTEGER NOT NULL DEFAULT 0;
