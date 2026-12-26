//! SPEC-0008 AC-2 (local date) and AC-10 (file).

#[cfg(unix)]
use std::process::Command;

use super::*;
use crate::health::forecast::{LocalDay, WallTime};

/// AC-2: runs `dst_child` in a fresh process with `TZ=America/New_York`.
#[cfg(unix)]
#[test]
fn dst_new_york() {
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(exe)
        .args(["--exact", "--ignored", "forecast_io::tests::dst_child"])
        .env("TZ", "America/New_York")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("1 passed"), "the child test ran: {stdout}");
}

#[cfg(unix)]
#[test]
#[ignore = "child of dst_new_york (needs TZ=America/New_York)"]
fn dst_child() {
    assert_eq!(std::env::var("TZ").as_deref(), Ok("America/New_York"));
    let day = |y, m, d| LocalDay::from_ymd(y, m, d);
    assert_eq!(local_day(1_772_953_199), day(2026, 3, 8), "01:59:59 EST");
    assert_eq!(local_day(1_772_953_200), day(2026, 3, 8), "03:00:00 EDT");
    assert_eq!(local_day(1_773_028_799), day(2026, 3, 8), "23:59:59 EDT");
    assert_eq!(
        local_day(1_773_028_800),
        day(2026, 3, 9),
        "midnight after 23 h"
    );
}

/// AC-2: `local_day(now)` agrees with `/bin/date` (retried once at midnight).
#[cfg(unix)]
#[test]
fn matches_date_command() {
    for _ in 0..2 {
        let now = crate::sampler::system::now_unix();
        let out = Command::new("/bin/date").arg("+%Y-%m-%d").output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let mine = local_day(now).map(LocalDay::format);
        if mine.as_deref() == Some(text.as_str()) {
            return;
        }
    }
    panic!("local_day(now) differs from /bin/date twice");
}

/// SPEC-0031 AC-8: `local_day(now)` is the date that Windows shows (retried once
/// at midnight), and times that no calendar has give nothing.
#[cfg(target_os = "windows")]
#[test]
fn windows_local_day() {
    let agrees = || {
        let mine = local_day(crate::sampler::system::now_unix());
        // SAFETY: no argument and no failure.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        mine.is_some()
            && mine == LocalDay::from_ymd(now.wYear.into(), now.wMonth.into(), now.wDay.into())
    };
    assert!(agrees() || agrees());
    // A day later is the next date in every time zone, also over the new year.
    let noon = |days: u64| local_day(1_798_718_400 + days * 86_400).map(LocalDay::format);
    let dates: Vec<_> = (0..4).map(noon).collect();
    assert!(
        dates.windows(2).all(|d| d[0].is_some() && d[0] < d[1]),
        "{dates:?}"
    );
    assert_eq!(local_day(u64::MAX), None);
}

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("breathbar-forecast-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// AC-10.
#[test]
fn file_cases() {
    let dir = temp_dir("file");
    let path = dir.join(FILE_NAME);
    assert_eq!(
        load(&path).unwrap(),
        DiskHistory::default(),
        "missing → empty"
    );

    let mut h = DiskHistory::default();
    let day = LocalDay::from_ymd(2026, 12, 20).unwrap();
    h.record(
        WallTime {
            unix: 1_797_757_200,
            day,
        },
        494_000,
        14_000,
    );
    save(&path, &h).unwrap();
    assert_eq!(load(&path).unwrap(), h);
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec![FILE_NAME.to_owned()], "no .tmp left");

    fs::write(&path, "{ \"version\": 1, \"capa").unwrap();
    assert!(matches!(load(&path), Err(LoadError::History(_))));
    let (opened, kept) = open(Some(path.clone()));
    assert_eq!(opened, DiskHistory::default());
    assert_eq!(kept.as_deref(), Some(path.as_path()));
    assert!(dir.join(BAD_FILE_NAME).exists());
    assert!(!path.exists());

    // Bytes that are not UTF-8: corrupt content, moved aside, saving stays on.
    let _ = fs::remove_file(dir.join(BAD_FILE_NAME));
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(load(&path), Err(LoadError::History(_))));
    let (opened, kept) = open(Some(path.clone()));
    assert_eq!(opened, DiskHistory::default());
    assert_eq!(kept.as_deref(), Some(path.as_path()));
    assert!(dir.join(BAD_FILE_NAME).exists());
    assert!(!path.exists());

    // A directory where the file should be: an I/O error disables saving.
    fs::create_dir_all(&path).unwrap();
    let (_, kept) = open(Some(path.clone()));
    assert_eq!(kept, None);
    let _ = fs::remove_dir_all(&dir);
}
