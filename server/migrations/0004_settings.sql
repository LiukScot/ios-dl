CREATE TABLE settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  -- Links that download at the same time.
  parallel INTEGER NOT NULL
);
