//! Test support: tests that need a program they may end, or a fresh process for
//! GTK, start this test program again and run one of its tests there.

use std::process::{Child, Command};
use std::time::{Duration, Instant};

const MODE: &str = "BREATHBAR_TEST_CHILD";

/// Runs only `test` (its full name), which reads `mode`.
pub fn command(test: &str, mode: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("this test program"));
    command
        .args(["--exact", test, "--ignored", "--nocapture"])
        .env(MODE, mode);
    command
}

/// `None` in the test run itself: such a test then has nothing to do.
pub fn mode() -> Option<String> {
    std::env::var(MODE).ok()
}

/// A program that this test started, ended at the latest when the test ends.
pub struct Started(pub Child);

impl Started {
    pub fn pid(&self) -> i32 {
        i32::try_from(self.0.id()).expect("a pid")
    }

    pub fn runs(&mut self) -> bool {
        self.0.try_wait().expect("the state of a child").is_none()
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        // Both also work for a child that has ended.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Asks again until there is an answer, for up to 20 s.
pub fn wait_for<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(answer) = ask() {
            return answer;
        }
        assert!(Instant::now() < end, "no {what} in 20 s");
        std::thread::sleep(Duration::from_millis(50));
    }
}
