//! Identifier policy: name validation/sanitization and generated identifiers.
//! Name handling lands in Phase 2.
//!
//! A generated identifier is a fixed-width base36 millisecond timestamp plus a
//! short random suffix, e.g. `0lm8x3k2qab9`. The timestamp prefix is zero-padded
//! to a fixed width so lexicographic order equals chronological order (the
//! base36 alphabet is in ascending ASCII order). The random suffix only breaks
//! ties within the same millisecond, so overall ordering stays time-sortable.

use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

const B36: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// Fixed width of the base36 timestamp prefix. 9 base36 digits hold up to
/// 36^9 ms ≈ year 5138, so the prefix never grows past this within any
/// realistic lifetime — keeping every identifier the same length and sortable.
const TIME_WIDTH: usize = 9;

/// Number of random base36 characters appended to break same-millisecond ties.
const RAND_LEN: usize = 3;

/// Generate a fresh time-sortable, path-friendly identifier (12 chars).
pub fn generate() -> anyhow::Result<String> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(anyhow::Error::from)?
        .as_millis();

    let mut id = encode_time(ms);
    for _ in 0..RAND_LEN {
        id.push(B36[rand::random_range(0..36usize)] as char);
    }
    Ok(id)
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
    buf.iter().map(|b| *b as char).collect()
}

/// Slugify a directory name into a path-safe prefix: lowercased, every
/// character outside `[a-z0-9-]` turned into `-`, runs of `-` collapsed, and
/// leading/trailing `-` trimmed. May return an empty string.
pub fn slug(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_dash = false;
    for c in s.chars() {
        let lc = c.to_ascii_lowercase();
        if lc.is_ascii_alphanumeric() {
            out.push(lc);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Reasons a user-supplied `--name` cannot be used as a worktree identifier.
#[derive(Debug, Error)]
pub enum NameError {
    #[error("name must not be empty")]
    Empty,
    #[error("name must not contain a path separator: {0:?}")]
    Separator(String),
    #[error("name must not contain `..`: {0:?}")]
    DotDot(String),
    #[error("name must not start with a dot: {0:?}")]
    LeadingDot(String),
    #[error("name must not contain leading or trailing whitespace: {0:?}")]
    Whitespace(String),
    #[error("name must not contain control characters: {0:?}")]
    Control(String),
}

/// Validate that `name` is safe to use directly as a path and branch component.
/// Valid names are accepted as-is; invalid ones are rejected (not rewritten).
pub fn validate_name(name: &str) -> Result<(), NameError> {
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.trim() != name {
        return Err(NameError::Whitespace(name.to_string()));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(NameError::Separator(name.to_string()));
    }
    if name.contains("..") {
        return Err(NameError::DotDot(name.to_string()));
    }
    if name.starts_with('.') {
        return Err(NameError::LeadingDot(name.to_string()));
    }
    if name.chars().any(char::is_control) {
        return Err(NameError::Control(name.to_string()));
    }
    Ok(())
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
        let id = generate().unwrap();
        assert_eq!(id.len(), TIME_WIDTH + RAND_LEN);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "path-friendly base36 only: {id}"
        );
    }

    #[test]
    fn generated_ids_are_unique() {
        assert_ne!(generate().unwrap(), generate().unwrap());
    }

    #[test]
    fn accepts_path_safe_names() {
        for name in ["fix-login", "NCR-1234", "x", "feature_v2.1"] {
            assert!(validate_name(name).is_ok(), "{name} should be valid");
        }
    }

    #[test]
    fn rejects_unsafe_names() {
        for name in [
            "", "a/b", "a\\b", "..", "../evil", ".hidden", " x", "x ", "a\tb",
        ] {
            assert!(validate_name(name).is_err(), "{name:?} should be rejected");
        }
    }

    #[test]
    fn slugifies_directory_names() {
        assert_eq!(slug("wtr"), "wtr");
        assert_eq!(slug("My Cool.Proj"), "my-cool-proj");
        assert_eq!(slug("a__b!!c"), "a-b-c");
        assert_eq!(slug("--lead--"), "lead");
        assert_eq!(slug("keep-dash"), "keep-dash");
        assert_eq!(slug("..."), "");
    }
}
