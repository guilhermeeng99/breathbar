//! The app in front on Windows (SPEC-0031 §3.8). There is no observer: the fast
//! job asks with `poll` before it drains. The list itself is `front_tracker`.

use std::sync::Arc;

use super::front_tracker::lock;
pub use super::front_tracker::{FrontSource, drain, known};

/// Asks once which app is in front: a pid, nobody (the last answer stays), or
/// "cannot say".
// SPEC-0031 fills this. Until then nobody can say.
pub fn poll(src: &Arc<FrontSource>) {
    lock(src).known = false;
}
