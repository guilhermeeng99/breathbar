//! Whose process it is, on Windows (SPEC-0032 §3.3): the user and the rights in
//! its token.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::OnceLock;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, IsWellKnownSid, PSID, TOKEN_ELEVATION, TOKEN_INFORMATION_CLASS,
    TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser, WinLocalServiceSid, WinLocalSystemSid,
    WinNetworkServiceSid,
};
use windows::Win32::System::Threading::OpenProcessToken;

/// Same session, same user, no system account, and not elevated unless
/// Breathbar is. Whatever cannot be read means no.
pub fn is_ours(process: &OwnedHandle, session: u32) -> bool {
    static ME: OnceLock<Option<(u32, Owner)>> = OnceLock::new();
    let me = ME.get_or_init(|| {
        let pid = i32::try_from(std::process::id()).ok()?;
        Some((
            super::ffi::session(pid)?,
            Owner::of(&super::ffi::open(pid)?)?,
        ))
    });
    let Some((my_session, me)) = me else {
        return false;
    };
    session == *my_session
        && Owner::of(process).is_some_and(|other| {
            // SAFETY: both ids are complete and their buffers are alive.
            let same_user = unsafe { EqualSid(me.user(), other.user()) }.is_ok();
            same_user && !other.is_service_account() && (me.elevated || !other.elevated)
        })
}

/// `TOKEN_USER` and the id it points to: 16 bytes and at most 68.
type UserBuffer = [u64; 16];

struct Owner {
    /// In a box, because it holds a pointer into itself and must not move.
    user: Box<UserBuffer>,
    elevated: bool,
}

impl Owner {
    fn of(process: &OwnedHandle) -> Option<Self> {
        let mut token = HANDLE::default();
        let process = HANDLE(process.as_raw_handle());
        // SAFETY: the handle is open and `token` lives through the call.
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
        // SAFETY: a valid handle that nothing else closes.
        let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
        let mut user = Box::new(UserBuffer::default());
        read(&token, TokenUser, user.as_mut())?;
        let mut elevation = TOKEN_ELEVATION::default();
        read(&token, TokenElevation, &mut elevation)?;
        Some(Self {
            user,
            elevated: elevation.TokenIsElevated != 0,
        })
    }

    fn user(&self) -> PSID {
        // SAFETY: `of` filled the buffer with a `TOKEN_USER`, which needs 8-byte
        // alignment as `u64` has.
        unsafe { (*self.user.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    /// SYSTEM, LOCAL SERVICE and NETWORK SERVICE are nobody's programs, also
    /// when Breathbar itself runs as one of them.
    fn is_service_account(&self) -> bool {
        [WinLocalSystemSid, WinLocalServiceSid, WinNetworkServiceSid]
            .into_iter()
            // SAFETY: the id is complete and its buffer is alive.
            .any(|kind| unsafe { IsWellKnownSid(self.user(), kind) }.as_bool())
    }
}

/// Fills `out`, which must be plain numbers and pointers. `None`: refused, or
/// `out` is too small.
fn read<T>(token: &OwnedHandle, class: TOKEN_INFORMATION_CLASS, out: &mut T) -> Option<()> {
    let mut len = 0u32;
    // SAFETY: the token is open and `out` is writable for its own size. Both
    // types it is called with accept any bytes.
    let done = unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            class,
            Some((&raw mut *out).cast()),
            size_of::<T>() as u32,
            &mut len,
        )
    };
    done.ok()
}
