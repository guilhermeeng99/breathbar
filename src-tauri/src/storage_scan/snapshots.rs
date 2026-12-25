//! Local Time Machine snapshots (SPEC-0018 §3.5): a count only (no size API).

#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const TIMEOUT: Duration = Duration::from_secs(10);

/// Lines of `tmutil listlocalsnapshots /` that name a snapshot.
#[cfg(any(test, target_os = "macos"))]
pub fn count_snapshots(stdout: &str) -> u32 {
    let n = stdout
        .lines()
        .filter(|l| l.trim_start().starts_with("com.apple.TimeMachine."))
        .count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Runs tmutil (stdin null, 10 s timeout, killed on expiry). `None` and one
/// `warn!` on a spawn error, a non-zero exit or the timeout.
#[cfg(target_os = "macos")]
pub fn local_snapshots() -> Option<u32> {
    let mut proc = match Command::new("/usr/bin/tmutil")
        .args(["listlocalsnapshots", "/"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(p) => p,
        Err(e) => {
            log::warn!("scan: tmutil not started ({e})");
            return None;
        }
    };
    let start = Instant::now();
    loop {
        match proc.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) | Err(_) => {
                let _ = proc.kill();
                let _ = proc.wait();
                log::warn!("scan: tmutil timed out");
                return None;
            }
        }
    }
    match proc.wait_with_output() {
        Ok(out) if out.status.success() => {
            Some(count_snapshots(&String::from_utf8_lossy(&out.stdout)))
        }
        Ok(out) => {
            log::warn!("scan: tmutil failed ({})", out.status);
            None
        }
        Err(e) => {
            log::warn!("scan: tmutil output unreadable ({e})");
            None
        }
    }
}

/// Only macOS keeps Time Machine snapshots.
#[cfg(not(target_os = "macos"))]
pub fn local_snapshots() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::count_snapshots;

    #[test]
    fn counts() {
        assert_eq!(count_snapshots(""), 0);
        assert_eq!(count_snapshots("Snapshots for disk /:\n"), 0);
        let two = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-19-101010.local\ncom.apple.TimeMachine.2026-12-20-101010.local\n";
        assert_eq!(count_snapshots(two), 2);
        assert_eq!(count_snapshots("garbage\n\u{0}\ncom.apple.other\n"), 0);
    }
}
