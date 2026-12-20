-- spec: docs/specs/profile-store.spec.md#provider-grants
ALTER TABLE profile_youtube ADD COLUMN page_id TEXT CHECK (
    page_id IS NULL OR page_id = 'owner' OR (
        length(page_id) BETWEEN 1 AND 32
        AND length(CAST(page_id AS BLOB)) = length(page_id)
        AND page_id NOT GLOB '*[^0-9]*'
    )
);
