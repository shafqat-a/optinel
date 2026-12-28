-- Links reuse the original encrypted columns and their strict no-sync
-- constraints. Pausing one provider must not affect any other provider.
BEGIN;
CREATE TABLE IF NOT EXISTS lastpass_settings (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    paused INTEGER NOT NULL DEFAULT 0 CHECK(paused IN (0,1))
);
INSERT OR IGNORE INTO lastpass_settings (id) VALUES (1);
COMMIT;
