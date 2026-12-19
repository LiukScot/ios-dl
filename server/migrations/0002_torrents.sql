CREATE TABLE torrents (
  download_id TEXT PRIMARY KEY REFERENCES downloads (id) ON DELETE CASCADE,
  info_hash TEXT NOT NULL UNIQUE,
  -- The .torrent file. A magnet link's is built from what its peers sent.
  metainfo BLOB NOT NULL,
  -- Inside the download folder; empty when the one file sits directly in it.
  folder TEXT NOT NULL,
  -- JSON list of the positions of the chosen files in the torrent.
  selected TEXT NOT NULL,
  -- 1 when the owner accepted that other people see the server's address.
  without_vpn INTEGER NOT NULL DEFAULT 0,
  uploaded INTEGER NOT NULL DEFAULT 0,
  seeding_seconds INTEGER NOT NULL DEFAULT 0,
  seeding_limit TEXT NOT NULL DEFAULT 'settings' CHECK (seeding_limit IN ('settings', 'none', 'own')),
  ratio REAL,
  -- Why a finished torrent no longer seeds; NULL while it does.
  stopped TEXT CHECK (stopped IN ('ratio', 'time', 'user', 'vpn', 'files', 'error'))
);

CREATE TABLE torrent_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  ask_without_vpn INTEGER NOT NULL DEFAULT 1,
  ratio REAL DEFAULT 2.0,
  days INTEGER DEFAULT 7,
  download_limit INTEGER,
  upload_limit INTEGER
);
INSERT INTO torrent_settings (id) VALUES (1);
