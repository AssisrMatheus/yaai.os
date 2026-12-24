//! TV account operations safe to repeat once after renewing an access token.
//! spec: docs/specs/youtube-source.spec.md#device-authorization

/// An unknown operation could be a write. Action 34 only checks a previous edit.
pub(crate) const fn read_only(action: i32) -> bool {
    matches!(action, 0 | 1 | 5 | 7 | 20..=23 | 29 | 32 | 34..=44 | 46..=52 | 54 | 56 | 57)
}

#[cfg(test)]
mod tests {
    use super::read_only;

    #[test]
    fn renews_discussion_and_confirmation_reads_without_replaying_edits() {
        for action in [20, 21, 22, 23, 34, 54, 56, 57] {
            assert!(read_only(action), "read {action}");
        }
        for action in [
            2, 3, 4, 6, 8, 9, 10, 11, 12, 13, 24, 25, 26, 27, 28, 30, 31, 33, 45, 53, 55,
        ] {
            assert!(!read_only(action), "unsafe replay {action}");
        }
    }
}
