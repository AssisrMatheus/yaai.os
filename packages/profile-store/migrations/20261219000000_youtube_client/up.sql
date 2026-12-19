-- spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
CREATE TABLE youtube_client (
    kind TEXT PRIMARY KEY CHECK (kind IN ('tv', 'custom')),
    client_id TEXT NOT NULL CHECK (length(trim(client_id)) > 0 AND client_id = trim(client_id)),
    client_secret TEXT NOT NULL CHECK (length(trim(client_secret)) > 0 AND client_secret = trim(client_secret)),
    script_url TEXT CHECK (script_url IS NULL OR (length(trim(script_url)) > 0 AND script_url = trim(script_url)))
) STRICT;
