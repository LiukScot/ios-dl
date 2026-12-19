-- JSON of what the user chose for this link. NULL for a torrent, and for a
-- link added before there was a choice, which gets the usual one.
ALTER TABLE downloads ADD COLUMN choices TEXT;

CREATE TABLE last_choices (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  choices TEXT NOT NULL
);
