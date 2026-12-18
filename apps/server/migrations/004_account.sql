-- Public device IDs stay distinct from token digests and reusable session rowids.
CREATE TABLE devices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id INTEGER NOT NULL UNIQUE REFERENCES sessions(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('web','client','unknown')),
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_seen INTEGER NOT NULL
);
INSERT INTO devices(session_id,kind,name,created_at,last_seen)
    SELECT id,'unknown','',expires_at-604800,expires_at-604800 FROM sessions;

CREATE TABLE preferences (
    user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    data TEXT NOT NULL CHECK (json_valid(data) AND json_type(data) = 'object')
);

-- Organization membership never grants access to another user's workspace.
CREATE TABLE organizations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    UNIQUE(owner_id, name)
);
CREATE TABLE memberships (
    organization_id INTEGER NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    accepted INTEGER NOT NULL DEFAULT 0 CHECK (accepted IN (0, 1)),
    PRIMARY KEY (organization_id, user_id)
);
CREATE INDEX user_memberships ON memberships(user_id, organization_id);
