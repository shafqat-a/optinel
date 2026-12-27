-- Existing Keychain entries remain local or cloud credentials. Only the
-- encrypted *link* belongs in this column, never the result of a lookup.
BEGIN;
ALTER TABLE credential_entries ADD COLUMN onepassword TEXT;
ALTER TABLE credential_entries ADD COLUMN onepassword_mode INTEGER
    CHECK (
      (onepassword IS NULL AND onepassword_mode IS NULL)
      OR (onepassword IS NOT NULL AND onepassword_mode IS NOT NULL
          AND onepassword_mode IN (1,2,3) AND sync_enabled = 0
          AND forward_to_agent = 0 AND username IS NULL AND password IS NULL
          AND private_key_path IS NULL AND private_key_content IS NULL
          AND passphrase IS NULL AND ssh_expect IS NULL
          AND cloud_id IS NOT NULL AND team_id IS NULL)
    );

CREATE TABLE IF NOT EXISTS onepassword_settings (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    paused INTEGER NOT NULL DEFAULT 0 CHECK(paused IN (0,1))
);
INSERT OR IGNORE INTO onepassword_settings (id) VALUES (1);
COMMIT;
