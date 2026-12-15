-- Copyright © 2026 AetherMail Contributors
-- SPDX-License-Identifier: Apache-2.0

CREATE TABLE messages (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    folder TEXT NOT NULL,
    remote_uid TEXT,
    subject TEXT NOT NULL DEFAULT '',
    sender TEXT NOT NULL DEFAULT '',
    recipients TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    received_at TEXT NOT NULL,
    is_read INTEGER NOT NULL DEFAULT 0 CHECK (is_read IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX messages_account_folder_received_idx
    ON messages (account_id, folder, received_at DESC);

CREATE VIRTUAL TABLE messages_fts USING fts5(
    subject,
    sender,
    recipients,
    body,
    content = 'messages',
    content_rowid = 'rowid',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER messages_ai AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts (rowid, subject, sender, recipients, body)
    VALUES (new.rowid, new.subject, new.sender, new.recipients, new.body);
END;

CREATE TRIGGER messages_ad AFTER DELETE ON messages BEGIN
    INSERT INTO messages_fts (messages_fts, rowid, subject, sender, recipients, body)
    VALUES ('delete', old.rowid, old.subject, old.sender, old.recipients, old.body);
END;

CREATE TRIGGER messages_au AFTER UPDATE ON messages BEGIN
    INSERT INTO messages_fts (messages_fts, rowid, subject, sender, recipients, body)
    VALUES ('delete', old.rowid, old.subject, old.sender, old.recipients, old.body);
    INSERT INTO messages_fts (rowid, subject, sender, recipients, body)
    VALUES (new.rowid, new.subject, new.sender, new.recipients, new.body);
END;
