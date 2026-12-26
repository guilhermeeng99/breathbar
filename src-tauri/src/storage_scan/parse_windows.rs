//! PURE parser of a `FileIdExtdDirectoryInfo` buffer (SPEC-0034 §3.4). Checks
//! every offset against the buffer, with no `unsafe`.

use super::entry::Entry;

/// The buffer is not the listing this code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError;

/// Calls `f` for every entry. `linked`: below a folder where hard links are
/// normal, so each file counts as "maybe linked".
// SPEC-0034 fills this.
#[allow(dead_code)]
pub fn parse(_buf: &[u8], _linked: bool, _f: impl FnMut(&Entry)) -> Result<(), ParseError> {
    Err(ParseError)
}
