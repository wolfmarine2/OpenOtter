-- A token is scoped to its owner's account and one configured destination.
CREATE TABLE integration_secrets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    name TEXT NOT NULL COLLATE NOCASE,
    target TEXT NOT NULL,
    sealed BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(owner_id, name)
);

-- Keep the immutable preview even after the linked secret has been deleted.
-- Never store bearer tokens, full destination URLs or webhook responses here.
CREATE TABLE approvals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    target TEXT NOT NULL,
    secret_id INTEGER,
    secret_name TEXT,
    title TEXT NOT NULL,
    input TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('pending','running','success','failed','rejected')),
    result TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX approvals_by_owner ON approvals(owner_id, status, id);
