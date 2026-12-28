-- Ids are UUIDs as text. Columns ending in _at are Unix seconds.

CREATE TABLE settings (
    id    INTEGER PRIMARY KEY CHECK (id = 1),
    value TEXT NOT NULL
) STRICT;

CREATE TABLE calendars (
    id      TEXT PRIMARY KEY,
    name    TEXT NOT NULL,
    color   TEXT NOT NULL,
    visible INTEGER NOT NULL
) STRICT;

CREATE TABLE lists (
    id   TEXT PRIMARY KEY,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE mail (
    id           TEXT PRIMARY KEY,
    message_id   TEXT NOT NULL UNIQUE,
    from_name    TEXT NOT NULL,
    from_address TEXT NOT NULL,
    subject      TEXT NOT NULL,
    body         TEXT NOT NULL,
    received_at  INTEGER NOT NULL
) STRICT;

CREATE TABLE tasks (
    id            TEXT PRIMARY KEY,
    list_id       TEXT NOT NULL REFERENCES lists (id) ON DELETE CASCADE,
    title         TEXT NOT NULL,
    notes         TEXT NOT NULL,
    due           TEXT,
    planned_at    INTEGER,
    minutes       INTEGER,
    repeat_rule   TEXT,
    repeat_except TEXT NOT NULL, -- JSON array of local times
    reminders     TEXT NOT NULL, -- JSON array
    mail_id       TEXT REFERENCES mail (id) ON DELETE SET NULL,
    created_at    INTEGER NOT NULL,
    completed_at  INTEGER
) STRICT;
CREATE INDEX tasks_list ON tasks (list_id);
CREATE INDEX tasks_planned ON tasks (planned_at);
CREATE INDEX tasks_completed ON tasks (completed_at);
CREATE INDEX tasks_mail ON tasks (mail_id);

CREATE TABLE steps (
    id       TEXT PRIMARY KEY,
    task_id  TEXT NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    title    TEXT NOT NULL,
    done     INTEGER NOT NULL
) STRICT;
CREATE INDEX steps_task ON steps (task_id, position);

CREATE TABLE events (
    id             TEXT PRIMARY KEY,
    calendar_id    TEXT NOT NULL REFERENCES calendars (id) ON DELETE CASCADE,
    title          TEXT NOT NULL,
    notes          TEXT NOT NULL,
    location       TEXT NOT NULL,
    start_local    TEXT NOT NULL,
    zone           TEXT,             -- NULL for all-day events
    length         INTEGER NOT NULL, -- minutes, or days for all-day events
    -- Only for narrowing down queries. All-day events are counted in UTC here.
    starts_at      INTEGER NOT NULL,
    ends_at        INTEGER NOT NULL,
    repeat_rule    TEXT,
    repeat_except  TEXT NOT NULL,
    reminders      TEXT NOT NULL,
    series_id      TEXT REFERENCES events (id) ON DELETE CASCADE,
    original_start TEXT,
    UNIQUE (series_id, original_start),
    CHECK ((series_id IS NULL) = (original_start IS NULL))
) STRICT;
CREATE INDEX events_calendar ON events (calendar_id);
CREATE INDEX events_time ON events (starts_at, ends_at);

-- Search. search_items gives every item a number, which search_text needs.
CREATE TABLE search_items (
    number  INTEGER PRIMARY KEY,
    kind    TEXT NOT NULL,
    item_id TEXT NOT NULL UNIQUE
) STRICT;

CREATE VIRTUAL TABLE search_text USING fts5 (
    title, body,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);

CREATE TRIGGER search_items_deleted AFTER DELETE ON search_items BEGIN
    DELETE FROM search_text WHERE rowid = old.number;
END;
-- Triggers, so that items deleted along with their list or calendar go too.
CREATE TRIGGER tasks_deleted AFTER DELETE ON tasks BEGIN
    DELETE FROM search_items WHERE item_id = old.id;
END;
CREATE TRIGGER events_deleted AFTER DELETE ON events BEGIN
    DELETE FROM search_items WHERE item_id = old.id;
END;
CREATE TRIGGER mail_deleted AFTER DELETE ON mail BEGIN
    DELETE FROM search_items WHERE item_id = old.id;
END;
