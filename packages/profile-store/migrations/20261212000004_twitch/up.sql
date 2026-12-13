-- spec: docs/specs/profile-store.spec.md#provider-grants
CREATE TABLE profile_twitch (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    client_id TEXT NOT NULL CHECK (length(trim(client_id)) > 0),
    credential TEXT NOT NULL CHECK (length(trim(credential)) > 0),
    PRIMARY KEY (profile_id, client_id)
) STRICT;
