-- spec: docs/specs/profile-store.spec.md#provider-grants
CREATE TABLE profile_plex (
    profile_id INTEGER PRIMARY KEY REFERENCES profile(id) ON DELETE CASCADE,
    credential TEXT NOT NULL CHECK (length(trim(credential)) > 0),
    machine_id TEXT CHECK (machine_id IS NULL OR length(trim(machine_id)) > 0)
) STRICT;

CREATE TABLE profile_jellyfin (
    profile_id INTEGER PRIMARY KEY REFERENCES profile(id) ON DELETE CASCADE,
    credential TEXT NOT NULL CHECK (length(trim(credential)) > 0),
    server TEXT NOT NULL CHECK (length(trim(server)) > 0),
    user_id TEXT NOT NULL CHECK (length(trim(user_id)) > 0)
) STRICT;

CREATE TABLE profile_youtube (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    client_id TEXT NOT NULL CHECK (length(trim(client_id)) > 0),
    credential TEXT NOT NULL CHECK (length(trim(credential)) > 0),
    PRIMARY KEY (profile_id, client_id)
) STRICT;
