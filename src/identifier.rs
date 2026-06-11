//! Identifier policy: name validation/sanitization and ULID generation.
//! Name handling lands in Phase 2.

use ulid::Ulid;

/// Generate a fresh time-sortable, path-friendly identifier.
pub fn generate() -> String {
    Ulid::new().to_string()
}
