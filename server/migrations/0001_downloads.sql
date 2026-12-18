CREATE TABLE downloads (
  id TEXT PRIMARY KEY,
  url TEXT NOT NULL,
  site TEXT NOT NULL,
  engine TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'paused', 'failed', 'done')),
  title TEXT,
  kind TEXT,
  received INTEGER NOT NULL DEFAULT 0,
  total INTEGER,
  files_done INTEGER NOT NULL DEFAULT 0,
  speed INTEGER NOT NULL DEFAULT 0,
  eta INTEGER,
  error_kind TEXT,
  error TEXT,
  created_at INTEGER NOT NULL,
  finished_at INTEGER
);
CREATE INDEX downloads_status ON downloads (status, created_at);

CREATE TABLE files (
  download_id TEXT NOT NULL REFERENCES downloads (id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  size INTEGER NOT NULL,
  PRIMARY KEY (download_id, path)
);

CREATE TABLE cookies (
  domain TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
