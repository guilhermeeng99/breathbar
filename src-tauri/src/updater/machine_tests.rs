//! SPEC-0022 AC-3 and AC-6 (machine part): the state machine with a fake `Source`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;

/// Scripted answers and call counts. `published` is shared with the fake so
/// `restart` can record the state published when it runs.
#[derive(Default)]
struct Fake {
    check: RefCell<Vec<Result<Option<&'static str>, SrcErr>>>,
    download: RefCell<Vec<Result<Vec<u8>, SrcErr>>>,
    install: RefCell<Vec<Result<(), SrcErr>>>,
    checks: Cell<u32>,
    installs: Cell<u32>,
    restarts: Cell<u32>,
    published: Rc<RefCell<Vec<UpdateStatus>>>,
    state_at_restart: RefCell<Option<UpdateStatus>>,
}

impl Source for &Fake {
    type Update = ();
    fn check(&self) -> Result<Option<Found<()>>, SrcErr> {
        self.checks.set(self.checks.get() + 1);
        let r = self.check.borrow_mut().remove(0);
        r.map(|v| {
            v.map(|version| Found {
                version: version.into(),
                update: (),
            })
        })
    }
    fn download(&self, _found: &Found<()>) -> Result<Vec<u8>, SrcErr> {
        self.download.borrow_mut().remove(0)
    }
    fn install(&self, staged: &Staged<()>) -> Result<(), SrcErr> {
        assert_eq!(staged.bytes, b"pkg");
        self.installs.set(self.installs.get() + 1);
        self.install.borrow_mut().remove(0)
    }
    fn restart(&self) {
        self.restarts.set(self.restarts.get() + 1);
        *self.state_at_restart.borrow_mut() = self.published.borrow().last().cloned();
    }
}

fn t(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
}

/// Runs `msg` and returns what was published during it.
fn run(m: &mut Machine<&Fake>, f: &Fake, msg: Msg, now: u64, auto: bool) -> Vec<UpdateStatus> {
    let start = f.published.borrow().len();
    let sink = f.published.clone();
    let r = m.handle(msg, t(now), auto, &mut |s| {
        sink.borrow_mut().push(s.clone())
    });
    assert_eq!(r, Ok(()), "{msg:?}");
    f.published.borrow()[start..].to_vec()
}

fn idle(last: Option<LastResult>) -> UpdateStatus {
    UpdateStatus::Idle { last }
}

fn ready(install_error: bool) -> UpdateStatus {
    UpdateStatus::Ready {
        version: "1.0.1".into(),
        install_error,
    }
}

/// A machine already in `Ready` for 1.0.1 with package `pkg`.
fn staged(f: &Fake) -> Machine<&Fake> {
    f.check.borrow_mut().push(Ok(Some("1.0.1")));
    f.download.borrow_mut().push(Ok(b"pkg".to_vec()));
    let mut m = Machine::new(f);
    run(&mut m, f, Msg::CheckNow, 0, true);
    assert_eq!(m.status(), ready(false));
    m
}

#[test]
fn none_is_idle_up_to_date() {
    let f = Fake::default();
    f.check.borrow_mut().push(Ok(None));
    let mut m = Machine::new(&f);
    assert_eq!(m.status(), idle(None));
    let out = run(&mut m, &f, Msg::Tick, 60, true);
    assert_eq!(
        out,
        [UpdateStatus::Checking, idle(Some(LastResult::UpToDate))]
    );
    assert_eq!(
        m.last(),
        Some(schedule::Attempt {
            at: t(60),
            ok: true
        })
    );
    assert!(m.wants_timer());
}

#[test]
fn found_downloads_then_ready_each_transition_once() {
    let f = Fake::default();
    f.check.borrow_mut().push(Ok(Some("1.0.1")));
    f.download.borrow_mut().push(Ok(b"pkg".to_vec()));
    let mut m = Machine::new(&f);
    let out = run(&mut m, &f, Msg::Tick, 60, true);
    assert_eq!(
        out,
        [
            UpdateStatus::Checking,
            UpdateStatus::Downloading {
                version: "1.0.1".into()
            },
            ready(false),
        ]
    );
    assert!(!m.wants_timer());
}

#[test]
fn check_and_download_errors_are_idle_failed() {
    for (check, download) in [
        (Err(SrcErr::Network), None),
        (Err(SrcErr::NotFound), None),
        (Ok(Some("1.0.1")), Some(Err(SrcErr::Signature))),
        (Ok(Some("1.0.1")), Some(Err(SrcErr::Network))),
    ] {
        let f = Fake::default();
        f.check.borrow_mut().push(check);
        f.download.borrow_mut().extend(download);
        let mut m = Machine::new(&f);
        let out = run(&mut m, &f, Msg::CheckNow, 5, true);
        assert_eq!(out.last(), Some(&idle(Some(LastResult::Failed))));
        assert_eq!(out.first(), Some(&UpdateStatus::Checking));
        assert_eq!(
            m.last(),
            Some(schedule::Attempt {
                at: t(5),
                ok: false
            })
        );
    }
}

#[test]
fn auto_off_ignores_tick_and_panel_but_honours_check_now() {
    let f = Fake::default();
    let mut m = Machine::new(&f);
    for msg in [Msg::Tick, Msg::PanelWillShow, Msg::PrefsChanged] {
        assert!(run(&mut m, &f, msg, 0, false).is_empty(), "{msg:?}");
    }
    assert_eq!(f.checks.get(), 0);
    f.check.borrow_mut().push(Ok(None));
    assert_eq!(run(&mut m, &f, Msg::CheckNow, 0, false).len(), 2);
    assert_eq!(f.checks.get(), 1);
}

#[test]
fn panel_and_prefs_follow_the_panel_rule() {
    let f = Fake::default();
    f.check.borrow_mut().extend([Ok(None), Ok(None)]);
    let mut m = Machine::new(&f);
    // No attempt yet: the panel checks; turning auto on does the same.
    assert_eq!(run(&mut m, &f, Msg::PanelWillShow, 0, true).len(), 2);
    // Fresh success: neither checks again.
    assert!(run(&mut m, &f, Msg::PanelWillShow, 600, true).is_empty());
    assert!(run(&mut m, &f, Msg::PrefsChanged, 600, true).is_empty());
    // A day later the panel checks again.
    assert_eq!(run(&mut m, &f, Msg::PrefsChanged, 24 * 3600, true).len(), 2);
    assert_eq!(f.checks.get(), 2);
}

#[test]
fn checks_are_skipped_in_ready() {
    let f = Fake::default();
    let mut m = staged(&f);
    for msg in [Msg::Tick, Msg::PanelWillShow, Msg::CheckNow] {
        assert!(run(&mut m, &f, msg, 30 * 3600, true).is_empty(), "{msg:?}");
    }
    assert_eq!(f.checks.get(), 1);
}

#[test]
fn apply_outside_ready_is_not_ready() {
    let f = Fake::default();
    f.check.borrow_mut().push(Ok(None));
    let mut m = Machine::new(&f);
    let mut sink = |_: &UpdateStatus| panic!("nothing to publish");
    assert_eq!(
        m.handle(Msg::Apply, t(0), true, &mut sink),
        Err(UpdateError::NotReady)
    );
    run(&mut m, &f, Msg::CheckNow, 0, true);
    assert_eq!(
        m.handle(Msg::Apply, t(1), true, &mut sink),
        Err(UpdateError::NotReady)
    );
    assert_eq!(m.status(), idle(Some(LastResult::UpToDate)));
    assert_eq!(f.installs.get(), 0);
}

#[test]
fn install_ok_restarts_exactly_once_while_installing() {
    let f = Fake::default();
    f.install.borrow_mut().push(Ok(()));
    let mut m = staged(&f);
    let out = run(&mut m, &f, Msg::Apply, 10, true);
    let installing = UpdateStatus::Installing {
        version: "1.0.1".into(),
    };
    assert_eq!(out, std::slice::from_ref(&installing));
    assert_eq!((f.installs.get(), f.restarts.get()), (1, 1));
    assert_eq!(*f.state_at_restart.borrow(), Some(installing));
}

#[test]
fn install_error_goes_back_to_ready_and_never_restarts() {
    let f = Fake::default();
    f.install
        .borrow_mut()
        .extend([Err(SrcErr::Install), Ok(())]);
    let mut m = staged(&f);
    let out = run(&mut m, &f, Msg::Apply, 10, true);
    assert_eq!(
        out,
        [
            UpdateStatus::Installing {
                version: "1.0.1".into()
            },
            ready(true),
        ]
    );
    assert_eq!(f.restarts.get(), 0);
    // The package is still staged: a second click installs it.
    run(&mut m, &f, Msg::Apply, 20, true);
    assert_eq!((f.installs.get(), f.restarts.get()), (2, 1));
}
