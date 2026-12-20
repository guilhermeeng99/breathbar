//! Health levels (SPEC-0006 §3.5). The engine itself arrives with SPEC-0007;
//! M1 only needs the level type and the storage thresholds.

pub mod thresholds;

use serde::Serialize;

/// Ordered: `Ok < Strained < Critical`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Level {
    Ok,
    Strained,
    Critical,
}
