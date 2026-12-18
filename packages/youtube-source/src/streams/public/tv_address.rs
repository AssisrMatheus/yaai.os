//! Native address preparation for TV player 32ecd6ef, timestamp 20802.
//! spec: docs/specs/tv-streams.spec.md#public-recording-request

/// Request only the TV player revision covered by the native operations below.
pub(super) const TIMESTAMP: u32 = 20802;

/// The TV player's media query alphabet.
const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";

/// Adjust just the unsigned client field. Re-encoding the rest breaks signed queries.
pub(super) fn complete(url: &mut String) -> bool {
    let Some((_, query)) = url.split_once('?') else {
        return true;
    };
    if query.split('&').any(|field| {
        let key = field.split('=').next().unwrap_or_default();
        field == "n" || key.eq_ignore_ascii_case("%6e")
    }) {
        return false;
    }
    let mut fields = query
        .split('&')
        .filter_map(|field| field.strip_prefix("n="));
    let Some(value) = fields.next() else {
        return true;
    };
    if fields.next().is_some() {
        return false;
    }
    let Some(result) = transform(value) else {
        return false;
    };
    let Some(range) = url.substr_range(value) else {
        return false;
    };
    url.replace_range(range, &result);
    true
}

/// Reduce signed TV offsets before indexing a nonempty field.
fn offset(value: i32, size: usize) -> Option<usize> {
    usize::try_from(value.rem_euclid(i32::try_from(size).ok()?)).ok()
}

/// Pin the operations and test vectors together with the TV client version.
/// Adjacent rotations are combined, reversing their signs across a reversal.
fn transform(value: &str) -> Option<String> {
    if !(3..=128).contains(&value.len()) {
        return None;
    }
    let mut data = value
        .bytes()
        .map(|byte| ALPHABET.iter().position(|&v| v == byte))
        .collect::<Option<Vec<_>>>()?;
    let size = data.len();
    data.rotate_right(offset(-996_717_528, size)?);
    data.swap(0, offset(1_757_451_404, size)?);
    let _ = data.remove(offset(-1_172_579_640, size)?);
    let mut previous = vec![19, 14, 54, 52, 38, 32, 25];
    for (index, byte) in data.iter_mut().enumerate() {
        *byte = byte
            .wrapping_sub(*previous.get(index)?)
            .checked_rem(ALPHABET.len())?;
        previous.push(*byte);
    }
    let size = data.len();
    data.reverse();
    data.rotate_right(offset(966_476_098, size)?);
    data.swap(0, offset(553_383_703, size)?);
    data.reverse();
    let _ = data.remove(offset(1_046_122_224, size)?);
    let size = data.len();
    data.swap(0, offset(2_035_138_898, size)?);
    data.swap(0, offset(-1_129_874_654, size)?);
    data.reverse();
    data.rotate_right(offset(446_451_813, size)?);
    data.into_iter()
        .map(|index| ALPHABET.get(index).copied().map(char::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed bytes and similarly named parameters stay byte-for-byte intact.
    #[test]
    fn changes_only_one_valid_media_field() {
        let mut url = String::from(
            "https://a.googlevideo.com/videoplayback?sn=abcdefghijklmnop&n=abcdefghijklmnop&sig=a%2Fb+z",
        );
        assert!(complete(&mut url));
        assert_eq!(
            url,
            "https://a.googlevideo.com/videoplayback?sn=abcdefghijklmnop&n=ho_PyIK6XTMxu5&sig=a%2Fb+z"
        );
        for field in [
            "n",
            "n=",
            "n=ab",
            "n=a/b",
            "n=abc&n=xyz",
            "n=abc&n",
            "n=abc&%6e=xyz",
            "%6E=abc&n=xyz",
        ] {
            assert!(!complete(&mut format!(
                "https://a.googlevideo.com/videoplayback?{field}"
            )));
        }
        assert!(transform(&"a".repeat(129)).is_none());
        assert!(transform("a-_").is_some());
    }

    /// Synthetic inputs cross two distinct rotation lengths.
    #[test]
    fn matches_tv_player() {
        assert_eq!(
            transform("abcdefghijklmnop").as_deref(),
            Some("ho_PyIK6XTMxu5")
        );
        assert_eq!(
            transform("0123456789abcdefghij").as_deref(),
            Some("_lqSKDYlSKk78LFcjp")
        );
    }
}
