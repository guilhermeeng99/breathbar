//! PURE: the category table of Linux (SPEC-0034 §3.5), in scan order.

use super::catalog::Unit;

// SPEC-0034 fills this. Empty: a scan then finds no category.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const CATALOG: &[Unit] = &[];
