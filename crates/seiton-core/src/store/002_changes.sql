-- What device sync needs to know. The other tables hold the same values in a
-- form that is easy to query.

-- A copy of this database must not keep the id: two devices would then make
-- different changes under one name.
CREATE TABLE this_device (
    id        INTEGER PRIMARY KEY CHECK (id = 1),
    device_id TEXT NOT NULL
) STRICT;

-- The latest change seen from every device, including this one.
CREATE TABLE seen (
    device TEXT PRIMARY KEY,
    stamp  INTEGER NOT NULL
) STRICT;

-- The latest value of every field, and which device set it when. An item is
-- there if its field "exists" is true.
CREATE TABLE fields (
    kind    TEXT NOT NULL,
    item_id TEXT NOT NULL,
    name    TEXT NOT NULL,
    value   TEXT NOT NULL, -- JSON
    stamp   INTEGER NOT NULL,
    device  TEXT NOT NULL,
    PRIMARY KEY (kind, item_id, name)
) STRICT;
CREATE INDEX fields_changed ON fields (device, stamp);
