//! PURE: the list of processes that `NtQuerySystemInformation` returns
//! (SPEC-0032 §3.3). Checks every offset against the buffer, with no `unsafe`.

/// One entry of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NtProc {
    pub pid: i32,
    pub ppid: Option<i32>,
    /// `CreateTime`, in units of 100 ns.
    pub start: u64,
    /// User plus kernel time, in units of 100 ns.
    pub cpu_100ns: u64,
    pub session: u32,
    /// The figure of Task Manager's Processes tab. `None`: the documented calls
    /// could not read it.
    pub private_bytes: Option<u64>,
    pub working_set: u64,
    pub name: String,
}

/// The buffer is not the list this code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NtLayout;

/// The offsets on x64. The crate hides the first five in `Reserved1`;
/// `ffi_windows` compares the others with it when it is compiled.
pub mod offset {
    pub const NEXT: usize = 0;
    pub const PRIVATE_WORKING_SET: usize = 8;
    pub const CREATE_TIME: usize = 32;
    pub const USER_TIME: usize = 40;
    pub const KERNEL_TIME: usize = 48;
    /// In bytes.
    pub const NAME_LENGTH: usize = 56;
    pub const NAME_POINTER: usize = 64;
    pub const PID: usize = 80;
    pub const PARENT: usize = 88;
    pub const SESSION: usize = 100;
    pub const WORKING_SET: usize = 144;
    /// Without the threads that follow.
    pub const SIZE: usize = 256;
}

/// `base` is the address the system wrote the buffer at: names are pointers.
pub fn parse(buf: &[u8], base: usize) -> Result<Vec<NtProc>, NtLayout> {
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        let end = at + offset::SIZE;
        let entry = buf.get(at..end).ok_or(NtLayout)?;
        let name = name(entry, buf, base)?;
        // Pid 0 is the time in which nothing runs.
        if let Some(pid) = pid(entry, offset::PID).filter(|&pid| pid > 0) {
            let user = time(entry, offset::USER_TIME)?;
            let kernel = time(entry, offset::KERNEL_TIME)?;
            out.push(NtProc {
                pid,
                ppid: pid_of_parent(entry),
                start: time(entry, offset::CREATE_TIME)?,
                cpu_100ns: user.checked_add(kernel).ok_or(NtLayout)?,
                session: u32_at(entry, offset::SESSION),
                private_bytes: Some(time(entry, offset::PRIVATE_WORKING_SET)?),
                working_set: u64_at(entry, offset::WORKING_SET),
                name,
            });
        }
        match u32_at(entry, offset::NEXT) as usize {
            0 => return Ok(out),
            next if next < offset::SIZE => return Err(NtLayout),
            next => at = at.checked_add(next).ok_or(NtLayout)?,
        }
    }
}

fn pid_of_parent(entry: &[u8]) -> Option<i32> {
    pid(entry, offset::PARENT).filter(|&pid| pid > 0)
}

/// `None` above `i32`: such a pid is left out (§3.3).
fn pid(entry: &[u8], at: usize) -> Option<i32> {
    i32::try_from(u64_at(entry, at)).ok()
}

/// A signed 64-bit value that is never negative in a real list.
fn time(entry: &[u8], at: usize) -> Result<u64, NtLayout> {
    let value = i64::from_ne_bytes(bytes(entry, at));
    u64::try_from(value).map_err(|_| NtLayout)
}

fn name(entry: &[u8], buf: &[u8], base: usize) -> Result<String, NtLayout> {
    let length = usize::from(u16::from_ne_bytes(bytes(entry, offset::NAME_LENGTH)));
    if length == 0 {
        return Ok(String::new());
    }
    let pointer = usize::try_from(u64_at(entry, offset::NAME_POINTER)).map_err(|_| NtLayout)?;
    let start = pointer.checked_sub(base).ok_or(NtLayout)?;
    let end = start.checked_add(length).ok_or(NtLayout)?;
    let text = buf.get(start..end).ok_or(NtLayout)?;
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair))
        .collect();
    Ok(String::from_utf16_lossy(&units))
}

fn u32_at(entry: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes(bytes(entry, at))
}

fn u64_at(entry: &[u8], at: usize) -> u64 {
    u64::from_ne_bytes(bytes(entry, at))
}

/// `entry` has `offset::SIZE` bytes, and every offset above ends before that.
fn bytes<const N: usize>(entry: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| entry[at + i])
}

/// The list knows `pid` as the documented calls do: they agree on its start, and
/// its private part is a part of its working set. A list with other offsets
/// cannot pass (§3.3).
pub fn agrees(list: &[NtProc], pid: i32, start: u64) -> bool {
    let me = list.iter().find(|p| p.pid == pid);
    me.is_some_and(|p| {
        let private = p.private_bytes.unwrap_or(0);
        p.start == start && 0 < private && private <= p.working_set
    })
}

/// Kept: 300 programs with 5,000 threads need about half of it.
pub const FIRST_BUFFER: usize = 1 << 20;
const MAX_BUFFER: usize = 64 << 20;
/// Room for programs that start between two calls.
const ROOM: usize = 64 << 10;

/// The next size after a buffer of `have` bytes was too small, `needed` being
/// what the system said. `None`: more than any real list.
pub fn next_buffer(have: usize, needed: usize) -> Option<usize> {
    let next = needed.max(have).checked_add(ROOM)?;
    (next <= MAX_BUFFER).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: usize = 0x7ff6_0000_0000;
    /// The first entry has two threads of 80 bytes behind it, then its name.
    const SECOND: usize = offset::SIZE + 2 * 80 + 16;

    fn put(buf: &mut [u8], at: usize, bytes: &[u8]) {
        buf[at..at + bytes.len()].copy_from_slice(bytes);
    }

    struct Entry {
        at: usize,
        next: u32,
        pid: u64,
        parent: u64,
        name: &'static str,
        name_at: usize,
    }

    fn write(buf: &mut [u8], e: &Entry) {
        let mut at = |field: usize, bytes: &[u8]| put(buf, e.at + field, bytes);
        at(offset::NEXT, &e.next.to_ne_bytes());
        at(offset::PRIVATE_WORKING_SET, &5_000_000i64.to_ne_bytes());
        at(
            offset::CREATE_TIME,
            &(133_000_000_000_000_000i64 + e.pid as i64).to_ne_bytes(),
        );
        at(offset::USER_TIME, &700i64.to_ne_bytes());
        at(offset::KERNEL_TIME, &300i64.to_ne_bytes());
        let name: Vec<u8> = e.name.encode_utf16().flat_map(u16::to_ne_bytes).collect();
        at(offset::NAME_LENGTH, &(name.len() as u16).to_ne_bytes());
        at(
            offset::NAME_POINTER,
            &((BASE + e.name_at) as u64).to_ne_bytes(),
        );
        at(offset::PID, &e.pid.to_ne_bytes());
        at(offset::PARENT, &e.parent.to_ne_bytes());
        at(offset::SESSION, &1u32.to_ne_bytes());
        at(offset::WORKING_SET, &9_000_000u64.to_ne_bytes());
        put(buf, e.name_at, &name);
    }

    fn two(first_pid: u64) -> Vec<u8> {
        let mut buf = vec![0xAAu8; SECOND + offset::SIZE + 32];
        write(
            &mut buf,
            &Entry {
                at: 0,
                next: SECOND as u32,
                pid: first_pid,
                parent: 0,
                name: "Notepad",
                name_at: SECOND - 16,
            },
        );
        write(
            &mut buf,
            &Entry {
                at: SECOND,
                next: 0,
                pid: 4242,
                parent: 808,
                name: "ação.exe",
                name_at: SECOND + offset::SIZE,
            },
        );
        buf
    }

    #[test]
    fn two_processes() {
        let list = parse(&two(808), BASE).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].pid, list[0].ppid, list[0].name.as_str()),
            (808, None, "Notepad")
        );
        assert_eq!(
            list[1],
            NtProc {
                pid: 4242,
                ppid: Some(808),
                start: 133_000_000_000_004_242,
                cpu_100ns: 1000,
                session: 1,
                private_bytes: Some(5_000_000),
                working_set: 9_000_000,
                name: "ação.exe".into(),
            }
        );
    }

    #[test]
    fn pids_that_are_left_out() {
        for pid in [0, 1 << 31, u64::MAX] {
            let list = parse(&two(pid), BASE).unwrap();
            assert_eq!(
                list.iter().map(|p| p.pid).collect::<Vec<_>>(),
                [4242],
                "{pid}"
            );
        }
        let mut buf = two(808);
        put(
            &mut buf,
            SECOND + offset::PARENT,
            &(1u64 << 40).to_ne_bytes(),
        );
        assert_eq!(parse(&buf, BASE).unwrap()[1].ppid, None);
    }

    #[test]
    fn rejects_broken_buffers() {
        let good = two(808);
        let broken = |at: usize, bytes: &[u8]| {
            let mut buf = good.clone();
            put(&mut buf, at, bytes);
            parse(&buf, BASE)
        };
        // Cut anywhere: an error or a shorter name's error, never a panic.
        for len in 0..good.len() - 16 {
            assert_eq!(parse(&good[..len], BASE), Err(NtLayout), "{len}");
        }
        for next in [1u32, 255, SECOND as u32 + 8 * 40, u32::MAX] {
            assert_eq!(
                broken(offset::NEXT, &next.to_ne_bytes()),
                Err(NtLayout),
                "{next}"
            );
        }
        for pointer in [0, BASE as u64 - 2, (BASE + good.len()) as u64 - 2, u64::MAX] {
            let got = broken(SECOND + offset::NAME_POINTER, &pointer.to_ne_bytes());
            assert_eq!(got, Err(NtLayout), "{pointer:x}");
        }
        for field in [
            offset::CREATE_TIME,
            offset::USER_TIME,
            offset::PRIVATE_WORKING_SET,
        ] {
            assert_eq!(
                broken(field, &(-1i64).to_ne_bytes()),
                Err(NtLayout),
                "{field}"
            );
        }
        assert_eq!(parse(&good, BASE + 4096), Err(NtLayout), "another base");
        // An entry inside another one, where every field happens to be 0.
        let mut empty = vec![0u8; 2 * offset::SIZE];
        put(&mut empty, offset::NEXT, &8u32.to_ne_bytes());
        assert_eq!(parse(&empty, BASE), Err(NtLayout));
    }

    #[test]
    fn a_name_without_text() {
        let mut buf = two(808);
        put(&mut buf, offset::NAME_LENGTH, &0u16.to_ne_bytes());
        put(&mut buf, offset::NAME_POINTER, &0u64.to_ne_bytes());
        assert_eq!(parse(&buf, BASE).unwrap()[0].name, "");
    }

    #[test]
    fn our_own_entry_must_agree() {
        let list = parse(&two(808), BASE).unwrap();
        let start = 133_000_000_000_004_242;
        assert!(agrees(&list, 4242, start));
        assert!(!agrees(&list, 4242, start + 1));
        assert!(!agrees(&list, 4243, start), "not in the list");
        let with = |private: Option<u64>, working_set: u64| {
            let mut p = list[1].clone();
            (p.private_bytes, p.working_set) = (private, working_set);
            agrees(&[p], 4242, start)
        };
        assert!(with(Some(9), 9));
        assert!(!with(Some(10), 9));
        assert!(!with(Some(0), 9), "an older Windows does not fill it");
        assert!(!with(None, 9));
    }

    #[test]
    fn buffer_sizes_end() {
        assert_eq!(next_buffer(FIRST_BUFFER, 3_000_000), Some(3_000_000 + ROOM));
        // A system that does not say how much: still larger.
        assert_eq!(next_buffer(FIRST_BUFFER, 0), Some(FIRST_BUFFER + ROOM));
        assert_eq!(next_buffer(FIRST_BUFFER, MAX_BUFFER), None);
        assert_eq!(next_buffer(FIRST_BUFFER, usize::MAX), None);
    }
}
