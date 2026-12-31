-- kora's library, step 1 (spec 006 data-model.md § Database schema).
-- Released steps never change: a later change is a new step.

CREATE TABLE library (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    counter INTEGER NOT NULL CHECK (counter >= 0)
) STRICT;

INSERT INTO library (id, counter) VALUES (1, 0);

CREATE TABLE show (
    id BLOB PRIMARY KEY CHECK (length(id) = 16),
    title TEXT NOT NULL,
    folded_title TEXT,
    description TEXT NOT NULL,
    address TEXT NOT NULL,
    podcast_guid TEXT,
    refresh_state INTEGER NOT NULL CHECK (refresh_state IN (0, 1, 2)),
    refresh_reason INTEGER CHECK (refresh_reason BETWEEN 1 AND 9),
    refresh_status INTEGER CHECK (refresh_status BETWEEN 0 AND 65535),
    CHECK ((refresh_state = 2) = (refresh_reason IS NOT NULL)),
    CHECK (CASE WHEN refresh_reason = 4 THEN refresh_status IS NOT NULL
                ELSE refresh_status IS NULL END)
) STRICT;

CREATE TABLE show_address (
    show BLOB NOT NULL REFERENCES show (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    address TEXT NOT NULL,
    PRIMARY KEY (show, position)
) STRICT;

CREATE TABLE feed_key (
    key TEXT PRIMARY KEY,
    show BLOB NOT NULL REFERENCES show (id) ON DELETE CASCADE
) STRICT;

CREATE INDEX feed_key_show ON feed_key (show);

CREATE TABLE episode (
    id BLOB PRIMARY KEY CHECK (length(id) = 16),
    show BLOB NOT NULL REFERENCES show (id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    folded_title TEXT,
    published INTEGER,
    duration_secs INTEGER CHECK (duration_secs >= 0),
    audio TEXT NOT NULL,
    publisher_id TEXT,
    enclosure TEXT NOT NULL,
    normalized_title TEXT NOT NULL,
    published_day INTEGER,
    in_feed INTEGER NOT NULL CHECK (in_feed IN (0, 1)),
    feed_order INTEGER NOT NULL CHECK (feed_order BETWEEN 0 AND 4294967295)
) STRICT;

CREATE INDEX episode_show ON episode (show);

-- Every identity a join replaced, and the identity it resolves to (spec 007,
-- ADR-019). A later join lowers `survivor`, so a lookup is one step. `kind`
-- is 1 for a show and 2 for an episode; its numbers never change meaning.
CREATE TABLE identity_join (
    replaced BLOB PRIMARY KEY CHECK (length(replaced) = 16),
    survivor BLOB NOT NULL CHECK (length(survivor) = 16),
    kind INTEGER NOT NULL CHECK (kind IN (1, 2)),
    CHECK (replaced <> survivor)
) STRICT;

-- An episode's show is fixed when the episode is first seen, except that a
-- show join moves the absorbed show's episodes to the survivor, in the same
-- transaction that records the join.
CREATE TRIGGER episode_show_moves_only_in_a_join
BEFORE UPDATE OF show ON episode
WHEN NEW.show IS NOT OLD.show
    AND NOT EXISTS (SELECT 1 FROM identity_join
                    WHERE replaced = OLD.show AND survivor = NEW.show AND kind = 1)
BEGIN
    SELECT RAISE(ABORT, 'an episode changes show only in a show join');
END;

-- A replaced identity never names a show or an episode again.
CREATE TRIGGER show_identity_not_replaced
BEFORE INSERT ON show
WHEN EXISTS (SELECT 1 FROM identity_join WHERE replaced = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'a replaced identity never returns');
END;

CREATE TRIGGER episode_identity_not_replaced
BEFORE INSERT ON episode
WHEN EXISTS (SELECT 1 FROM identity_join WHERE replaced = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'a replaced identity never returns');
END;

CREATE TABLE chapter (
    episode BLOB NOT NULL REFERENCES episode (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    title TEXT NOT NULL,
    start_ms INTEGER NOT NULL CHECK (start_ms >= 0),
    end_ms INTEGER CHECK (end_ms >= 0),
    url TEXT,
    PRIMARY KEY (episode, position)
) STRICT;

CREATE TABLE listening (
    episode BLOB PRIMARY KEY REFERENCES episode (id) ON DELETE CASCADE,
    seek_counter INTEGER CHECK (seek_counter >= 0),
    seek_ms INTEGER CHECK (seek_ms >= 0),
    furthest_counter INTEGER CHECK (furthest_counter >= 0),
    furthest_ms INTEGER CHECK (furthest_ms >= 0),
    played_counter INTEGER CHECK (played_counter >= 0),
    played INTEGER CHECK (played IN (0, 1)),
    CHECK ((seek_counter IS NULL) = (seek_ms IS NULL)),
    CHECK ((furthest_counter IS NULL) = (furthest_ms IS NULL)),
    CHECK ((played_counter IS NULL) = (played IS NULL))
) STRICT;

CREATE TABLE queue_entry (
    episode BLOB PRIMARY KEY REFERENCES episode (id) ON DELETE CASCADE,
    member_counter INTEGER CHECK (member_counter >= 0),
    member INTEGER CHECK (member IN (0, 1)),
    index_counter INTEGER CHECK (index_counter >= 0),
    index_text TEXT,
    CHECK ((member_counter IS NULL) = (member IS NULL)),
    CHECK ((index_counter IS NULL) = (index_text IS NULL))
) STRICT;

CREATE INDEX queue_entry_order ON queue_entry (member, index_text, episode);
