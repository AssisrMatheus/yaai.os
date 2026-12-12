-- spec: docs/specs/profile-store.spec.md#queue-labels
ALTER TABLE profile ADD COLUMN queue_labels_json TEXT CHECK (
    queue_labels_json IS NULL OR (
        queue_json IS NOT NULL
        AND json_valid(queue_labels_json) AND json_type(queue_labels_json) = 'array'
    )
);
