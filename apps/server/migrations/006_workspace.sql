CREATE TABLE spaces (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    name TEXT NOT NULL COLLATE NOCASE,
    color TEXT NOT NULL,
    UNIQUE(owner_id, name),
    UNIQUE(owner_id, id)
);
CREATE TABLE space_bots (
    bot_id INTEGER PRIMARY KEY,
    owner_id INTEGER NOT NULL,
    space_id INTEGER NOT NULL,
    FOREIGN KEY(owner_id,bot_id) REFERENCES bots(owner_id,id) ON DELETE CASCADE,
    FOREIGN KEY(owner_id,space_id) REFERENCES spaces(owner_id,id) ON DELETE CASCADE
);
CREATE INDEX space_members ON space_bots(space_id);

CREATE TABLE todos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL,
    bot_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    details TEXT NOT NULL,
    done INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY(owner_id,bot_id) REFERENCES bots(owner_id,id) ON DELETE CASCADE
);
CREATE INDEX todos_by_owner ON todos(owner_id,done,id);

CREATE TABLE files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL,
    bot_id INTEGER NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE,
    content TEXT NOT NULL,
    pinned INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(bot_id,name),
    FOREIGN KEY(owner_id,bot_id) REFERENCES bots(owner_id,id) ON DELETE CASCADE
);

ALTER TABLE messages ADD COLUMN reply_to INTEGER REFERENCES messages(id) ON DELETE SET NULL;
CREATE INDEX message_replies ON messages(reply_to);
ALTER TABLE messages ADD COLUMN forwarded_to INTEGER REFERENCES bots(id) ON DELETE SET NULL;
CREATE INDEX message_delegations ON messages(forwarded_to);
ALTER TABLE messages ADD COLUMN reaction TEXT NOT NULL DEFAULT '';
ALTER TABLE chats ADD COLUMN last_read INTEGER NOT NULL DEFAULT 0;
-- Upgrading should not turn the entire chat history into new notifications.
UPDATE chats SET last_read=coalesce((SELECT max(id) FROM messages WHERE chat_id=chats.id),0);
