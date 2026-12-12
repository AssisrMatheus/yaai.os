-- spec: docs/specs/profile-store.spec.md#device-storage
CREATE TABLE profile (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    display_name TEXT NOT NULL CHECK (
        length(display_name) BETWEEN 1 AND 64
        AND display_name = trim(display_name)
        AND instr(display_name, char(0)) = 0
    ),
    queue_json TEXT CHECK (
        queue_json IS NULL OR (json_valid(queue_json) AND json_type(queue_json) = 'object')
    ),
    searches_json TEXT NOT NULL DEFAULT '[]' CHECK (
        json_valid(searches_json) AND json_type(searches_json) = 'array'
        AND json_array_length(searches_json) <= 20
    )
) STRICT;
