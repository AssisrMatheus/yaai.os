-- spec: docs/specs/device-store.spec.md#authorization
DROP TABLE youtube_authorization;
CREATE TABLE youtube_authorization (
    client_id TEXT NOT NULL PRIMARY KEY CHECK (length(client_id) > 0),
    credential BLOB NOT NULL CHECK (length(credential) > 28)
);
