//! Identifier policy: name validation/sanitization and generated identifiers.
//! Name handling lands in Phase 2.
//!
//! A generated identifier is a fixed-width base36 millisecond timestamp plus a
//! short random suffix, e.g. `0lm8x3k2qab9`. The timestamp prefix is zero-padded
//! to a fixed width so lexicographic order equals chronological order (the
//! base36 alphabet is in ascending ASCII order). The random suffix only breaks
//! ties within the same millisecond, so overall ordering stays time-sortable.

use std::time::{SystemTime, UNIX_EPOCH};

const B36: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// Fixed width of the base36 timestamp prefix. 9 base36 digits hold up to
/// 36^9 ms ≈ year 5138, so the prefix never grows past this within any
/// realistic lifetime — keeping every identifier the same length and sortable.
const TIME_WIDTH: usize = 9;

/// Number of random base36 characters appended to break same-millisecond ties.
const RAND_LEN: usize = 3;

/// Generate a fresh time-sortable, path-friendly identifier (12 chars).
pub fn generate() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before the Unix epoch")
        .as_millis();

    let mut id = encode_time(ms);
    for _ in 0..RAND_LEN {
        id.push(B36[rand::random_range(0..36usize)] as char);
    }
    id
}

/// Encode `ms` as base36, zero-padded on the left to `TIME_WIDTH`. The width
/// holds timestamps up to year ~5138, so realistic values always fit.
fn encode_time(ms: u128) -> String {
    let mut buf = [b'0'; TIME_WIDTH];
    let mut n = ms;
    for slot in buf.iter_mut().rev() {
        if n == 0 {
            break;
        }
        *slot = B36[(n % 36) as usize];
        n /= 36;
    }
    String::from_utf8(buf.to_vec()).expect("base36 is valid ASCII")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_prefix_is_fixed_width() {
        assert_eq!(encode_time(0).len(), TIME_WIDTH);
        assert_eq!(encode_time(1_749_000_000_000).len(), TIME_WIDTH);
    }

    #[test]
    fn time_prefix_is_lexicographically_sortable() {
        assert!(encode_time(1_000) < encode_time(2_000));
        assert!(encode_time(1_749_000_000_000) < encode_time(1_749_000_000_001));
        assert!(encode_time(35) < encode_time(36)); // crosses a base36 digit boundary
    }

    #[test]
    fn generated_id_has_expected_shape() {
        let id = generate();
        assert_eq!(id.len(), TIME_WIDTH + RAND_LEN);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "path-friendly base36 only: {id}"
        );
    }

    #[test]
    fn generated_ids_are_unique() {
        assert_ne!(generate(), generate());
    }
}
