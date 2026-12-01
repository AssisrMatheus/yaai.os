//! Detect protected vocabulary without writing it into the repository.
//! spec: docs/specs/architecture-checks.spec.md#source-privacy

/// Fingerprints of the case-folded identifiers marked private by the owner.
const FORBIDDEN: &[(usize, u64)] = &[
    (9, 0xf499_13cc_8d91_3ccd),
    (11, 0x58df_726a_9077_9bda),
    (10, 0x464c_ea4d_ad4d_11fd),
    (18, 0xd8df_af8e_3501_4b07),
    (17, 0x8080_d619_19a6_56ba),
    (18, 0x2676_2d59_df8e_67fc),
    (12, 0x1a61_66e5_2256_45ce),
];

/// Base of the rolling polynomial; cached fingerprints avoid publishing the vocabulary.
const BASE: u64 = 257;

/// Fingerprint one window, folding overflow in exactly the same way as a window slide.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |hash, byte| {
        hash.wrapping_mul(BASE).wrapping_add(u64::from(*byte))
    })
}

/// Match an identifier anywhere on a line, including a larger package or skill name.
fn contains(bytes: &[u8], size: usize, target: u64) -> bool {
    let Some(first) = bytes.get(..size) else {
        return false;
    };
    let mut hash = fingerprint(first);
    let coefficient = BASE.wrapping_pow(u32::try_from(size).unwrap_or(u32::MAX));
    if hash == target {
        return true;
    }
    bytes.iter().zip(bytes.iter().skip(size)).any(|(old, new)| {
        hash = hash
            .wrapping_mul(BASE)
            .wrapping_add(u64::from(*new))
            .wrapping_sub(u64::from(*old).wrapping_mul(coefficient));
        hash == target
    })
}

/// Return the first matching line without reproducing the identifier in the diagnostic.
#[must_use]
pub fn first_line(source: &str) -> Option<usize> {
    lines(source, FORBIDDEN)
}

/// Ignore casing, preserve original line numbers and scan embedded spellings as well as identifiers.
fn lines(source: &str, vocabulary: &[(usize, u64)]) -> Option<usize> {
    source
        .lines()
        .position(|line| {
            let lower = line.to_lowercase();
            vocabulary
                .iter()
                .any(|&(size, target)| contains(lower.as_bytes(), size, target))
        })
        .map(|n| n.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Case, path and package punctuation cannot hide a protected identifier.
    #[test]
    fn private_source_identifiers_are_reported_without_echoing() {
        let forbidden = [
            (14, fingerprint(b"example-author")),
            (10, fingerprint(b"samplecorp")),
        ];
        assert_eq!(
            lines("ok\nhttps://code/EXAMPLE-author/pkg", &forbidden),
            Some(2)
        );
        assert_eq!(lines("@new-SampleCorpMore/pkg", &forbidden), Some(1));
        assert_eq!(lines("an unrelated example", &forbidden), None);
    }
}
