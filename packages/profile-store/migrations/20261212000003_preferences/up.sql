-- spec: docs/specs/profile-store.spec.md#preferences
ALTER TABLE profile ADD COLUMN preferences_json TEXT CHECK (
    preferences_json IS NULL OR (
        length(CAST(preferences_json AS BLOB)) <= 4096
        AND json_valid(preferences_json) AND json_type(preferences_json) = 'object'
    )
);
