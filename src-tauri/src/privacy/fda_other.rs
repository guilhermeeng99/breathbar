//! Windows and Linux have no Full Disk Access (SPEC-0034 §3.6): the sibling of
//! `fda.rs` answers without touching a file, so none of its steps is shown.

use std::path::Path;

use super::FdaState;

/// The `open_dir` error that means the system refused the access. Nothing
/// answers it here: there is no system prompt to refuse.
pub const DENIED: i32 = i32::MIN;

/// Opens and closes the directory `home/rel`; `Err(code)` on failure.
pub trait Opener {
    fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32>;
}

pub struct RealOpener;

impl Opener for RealOpener {
    fn open_dir(&self, _home: &Path, _rel: &str) -> Result<(), i32> {
        Ok(())
    }
}

pub fn probe(_home: &Path, _opener: &dyn Opener) -> FdaState {
    FdaState::Granted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn granted_without_touching_a_file() {
        struct Untouched;
        impl Opener for Untouched {
            fn open_dir(&self, _: &Path, rel: &str) -> Result<(), i32> {
                panic!("{rel} was opened");
            }
        }
        let nowhere = Path::new("/nonexistent-bb");
        assert_eq!(probe(nowhere, &Untouched), FdaState::Granted);
        assert_eq!(RealOpener.open_dir(nowhere, "Downloads"), Ok(()));
    }
}
