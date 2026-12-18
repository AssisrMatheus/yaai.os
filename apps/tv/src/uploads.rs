//! A channel's uploads inside the batch that playback resolves cards against.
//! spec: docs/specs/youtube-source.spec.md#search-and-subscriptions

/// Playback resolves a displayed card against the batch, so keep a channel's uploads in it.
/// Returns where the added items start and, in shelf order, where every upload sits.
/// An upload the search already returned keeps its place, so the channel still lists it.
pub(crate) fn keep<T, K: PartialEq + ?Sized>(
    batch: &mut Vec<T>,
    uploads: Vec<T>,
    id: impl Fn(&T) -> &K,
) -> (usize, Vec<usize>) {
    let start = batch.len();
    let order = uploads
        .into_iter()
        .map(|upload| {
            batch
                .iter()
                .position(|known| id(known) == id(&upload))
                .unwrap_or_else(|| {
                    let at = batch.len();
                    batch.push(upload);
                    at
                })
        })
        .collect();
    (start, order)
}

#[cfg(test)]
mod tests {
    use super::keep;

    #[test]
    fn a_channel_lists_an_upload_the_search_already_returned() {
        let mut batch = vec![("a", 1), ("b", 2)];
        let (start, order) = keep(&mut batch, vec![("c", 3), ("b", 9), ("d", 4)], |item| {
            item.0
        });
        assert_eq!(start, 2);
        assert_eq!(order, [2, 1, 3]);
        assert_eq!(batch, [("a", 1), ("b", 2), ("c", 3), ("d", 4)]);
    }
}
