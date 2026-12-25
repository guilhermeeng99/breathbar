//! The windows of other programs on Linux that can be asked to close
//! (SPEC-0032 §3.6), through a connection of its own to the X server.

/// One window with a known program that accepts a request to close.
#[allow(dead_code)] // SPEC-0032 lists them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct X11Window {
    pub id: u64,
    pub pid: i32,
}

// SPEC-0032 fills this. Empty is also the answer when GTK does not run on X11.
#[allow(dead_code)]
pub fn list() -> Vec<X11Window> {
    Vec::new()
}
