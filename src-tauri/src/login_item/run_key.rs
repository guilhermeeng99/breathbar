//! PURE: the value of the `Run` key that starts Breathbar with Windows
//! (SPEC-0035 §3.2).

use crate::start::LOGIN_ARG;

/// The longest command of a `Run` value that Microsoft documents.
const MAX_UTF16: usize = 260;

/// `"<exe>" --login`; `None` for a path that the value cannot hold.
pub fn command(exe: &str) -> Option<String> {
    let command = format!("\"{exe}\" {LOGIN_ARG}");
    let fits = command.encode_utf16().count() <= MAX_UTF16;
    (fits && !exe.contains('"')).then_some(command)
}

/// 0 off, 1 on, 2 turned off in Windows itself. `run` is our value and
/// `approved` what Windows says about it.
pub fn status(run: Option<&str>, approved: Option<&[u8]>, exe: &str) -> isize {
    // Another copy of Breathbar starts then, not this one: off.
    let ours = run
        .and_then(quoted_program)
        .is_some_and(|program| program.to_lowercase() == exe.to_lowercase());
    match (ours, approved.is_some_and(turned_off)) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    }
}

/// The program of `"<program>" arguments`.
fn quoted_program(command: &str) -> Option<&str> {
    let (program, _) = command.strip_prefix('"')?.split_once('"')?;
    Some(program)
}

/// What Task Manager and Settings write is not documented. The rule is the one of
/// the `auto-launch` crate: 12 bytes, and the last 8 are the time of the change,
/// all zero while the program may start. Any other shape says nothing.
fn turned_off(approved: &[u8]) -> bool {
    approved.len() == 12 && approved[4..].iter().any(|byte| *byte != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\José da Silva\AppData\Local\Breathbar\breathbar.exe";
    const ON: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    /// Task Manager, "Disabled": 3, then the time.
    const OFF: [u8; 12] = [3, 0, 0, 0, 0x9c, 0x1f, 0x55, 0x3e, 0x11, 0x76, 0xdc, 0x01];

    #[test]
    fn what_is_written_reads_back_as_on() {
        let run = command(EXE).unwrap();
        assert_eq!(run, format!("\"{EXE}\" --login"));
        assert_eq!(status(Some(&run), None, EXE), 1);
        assert_eq!(status(Some(&run), Some(&ON), EXE), 1);
    }

    #[test]
    fn the_command_has_at_most_260_units() {
        // Two quotes, a space and `--login` are 10; an emoji is two units.
        let fits = format!(r"C:\{}😀", "é".repeat(245));
        let command_that_fits = command(&fits).unwrap();
        assert_eq!(command_that_fits.encode_utf16().count(), 260);
        assert_eq!(command(&format!("{fits}x")), None, "261 units");
        assert_eq!(command(r#"C:\a"b\breathbar.exe"#), None, "a quote");
    }

    #[test]
    fn only_our_program_counts() {
        let shouted = command(&EXE.to_uppercase()).unwrap();
        assert!(shouted.contains("JOSÉ"), "{shouted}");
        assert_eq!(status(Some(&shouted), None, EXE), 1, "another case");
        let without_the_argument = format!("\"{EXE}\"");
        assert_eq!(status(Some(&without_the_argument), None, EXE), 1);
        for other in [
            None,
            Some(r#""C:\Program Files\Breathbar\breathbar.exe" --login"#),
            Some(r#""C:\Users\José da Silva\AppData\Local\Breathbar\breathbar.exe.bak""#),
            Some(EXE),
            Some("\"C:\\Users\\José da Silva"),
            Some("\"\""),
            Some(""),
        ] {
            assert_eq!(status(other, None, EXE), 0, "{other:?}");
            assert_eq!(status(other, Some(&OFF), EXE), 0, "{other:?}, turned off");
        }
    }

    #[test]
    fn windows_can_turn_it_off() {
        let run = command(EXE).unwrap();
        let status_of = |approved: &[u8]| status(Some(&run), Some(approved), EXE);
        assert_eq!(status_of(&OFF), 2);
        let mut only_the_last = ON;
        only_the_last[11] = 1;
        assert_eq!(status_of(&only_the_last), 2);
        let mut first_of_the_time = ON;
        first_of_the_time[4] = 1;
        assert_eq!(status_of(&first_of_the_time), 2);
        // No time, whatever the first four bytes say, and shapes nobody has seen.
        assert_eq!(status_of(&[3, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]), 1);
        assert_eq!(status_of(&OFF[..11]), 1);
        assert_eq!(status_of(&[OFF.as_slice(), &[1]].concat()), 1);
        assert_eq!(status_of(&[]), 1);
    }
}
