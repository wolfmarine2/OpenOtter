CREATE TABLE bots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    name TEXT NOT NULL COLLATE NOCASE,
    instructions TEXT NOT NULL,
    memory TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (owner_id, name),
    UNIQUE (owner_id, id)
);
CREATE TABLE chats (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    title TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (owner_id, id)
);
CREATE INDEX chats_recent ON chats(owner_id, updated_at DESC);
-- Composite foreign keys also enforce tenant boundaries when changing participants.
CREATE TABLE chat_bots (
    owner_id INTEGER NOT NULL,
    chat_id INTEGER NOT NULL,
    bot_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (chat_id, bot_id),
    FOREIGN KEY(owner_id, chat_id) REFERENCES chats(owner_id, id) ON DELETE CASCADE,
    FOREIGN KEY(owner_id, bot_id) REFERENCES bots(owner_id, id)
);
CREATE TABLE messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK(role IN ('user', 'assistant')),
    author TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX messages_history ON messages(chat_id, id);
CREATE TABLE routines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL,
    bot_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    prompt TEXT NOT NULL,
    interval_minutes INTEGER NOT NULL,
    enabled INTEGER NOT NULL,
    next_run INTEGER NOT NULL,
    FOREIGN KEY(owner_id, bot_id) REFERENCES bots(owner_id, id)
);
CREATE INDEX routines_due ON routines(enabled, next_run);
CREATE INDEX routines_by_user ON routines(owner_id);
CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    routine_id INTEGER NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK(status IN ('running', 'success', 'error')),
    output TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX runs_history ON runs(routine_id, id);
CREATE UNIQUE INDEX one_active_run ON runs(routine_id) WHERE status = 'running';
CREATE TABLE pages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    share_id TEXT UNIQUE,
    updated_at INTEGER NOT NULL
);
CREATE INDEX pages_recent ON pages(owner_id, updated_at DESC);
