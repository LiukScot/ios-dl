-- Finished downloads, kept after their files and their row in `downloads` go.
CREATE TABLE history (
  id INTEGER PRIMARY KEY,
  -- Not a foreign key: the download can be gone.
  download_id TEXT NOT NULL UNIQUE,
  url TEXT NOT NULL,
  site TEXT NOT NULL,
  title TEXT,
  kind TEXT,
  size INTEGER NOT NULL,
  finished_at INTEGER NOT NULL
);
-- An incognito download leaves no row in `history`.
ALTER TABLE downloads ADD COLUMN incognito INTEGER NOT NULL DEFAULT 0;
-- What the program wrote in the last failed attempt, without links and cookies.
ALTER TABLE downloads ADD COLUMN log TEXT;
