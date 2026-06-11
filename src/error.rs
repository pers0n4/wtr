//! Exit-code policy for wtr's own failures, kept distinct from a launched
//! child's exit code. Follows the `env`/`timeout` launcher convention so a
//! child returning, say, 1 is never confused with wtr failing to launch it.

use std::io::ErrorKind;

/// wtr could not prepare the worktree or otherwise failed around launch.
pub const WTR_ERROR: i32 = 125;
/// The child command was found but could not be executed.
pub const NOT_EXECUTABLE: i32 = 126;
/// The child command could not be found.
pub const NOT_FOUND: i32 = 127;

/// Map a failure to spawn the child command to its conventional exit code.
pub fn spawn_exit_code(kind: ErrorKind) -> i32 {
    match kind {
        ErrorKind::NotFound => NOT_FOUND,
        ErrorKind::PermissionDenied => NOT_EXECUTABLE,
        _ => WTR_ERROR,
    }
}
