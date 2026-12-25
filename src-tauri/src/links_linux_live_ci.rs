//! What only a session bus shows (SPEC-0034 §3.8): CI has one, without a file
//! manager, so the test is one itself. No window opens. The only program that is
//! started is `touch`, in a folder of the test.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use gio::glib;

use super::*;
use crate::storage_scan::reader_tests::Fixture;

const INTERFACE: &str = r#"<node><interface name="org.freedesktop.FileManager1">
  <method name="ShowItems">
    <arg type="as" direction="in"/><arg type="s" direction="in"/>
  </method>
  <method name="ShowFolders">
    <arg type="as" direction="in"/><arg type="s" direction="in"/>
  </method>
</interface></node>"#;

type Call = (String, Vec<String>);

/// A file manager that only writes down what it is asked. It lives until the
/// test program ends.
fn fake_file_manager() -> Receiver<Call> {
    let (calls, heard) = mpsc::channel();
    let (ready, started) = mpsc::channel();
    std::thread::spawn(move || {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
                let node = gio::DBusNodeInfo::for_xml(INTERFACE).unwrap();
                let interface = node.lookup_interface(SERVICE).unwrap();
                let _object = bus
                    .register_object(OBJECT, &interface)
                    .method_call(move |_, _, _, _, method, parameters, invocation| {
                        let (uris, _) = parameters.get::<(Vec<String>, String)>().unwrap();
                        let _ = calls.send((method.to_owned(), uris));
                        invocation.return_value(None);
                    })
                    .build()
                    .unwrap();
                let _owner = gio::bus_own_name_on_connection(
                    &bus,
                    SERVICE,
                    gio::BusNameOwnerFlags::NONE,
                    move |_, _| {
                        let _ = ready.send(());
                    },
                    |_, _| {},
                );
                glib::MainLoop::new(Some(&context), false).run();
            })
            .unwrap();
    });
    started.recv_timeout(Duration::from_secs(10)).unwrap();
    heard
}

#[test]
#[ignore = "real computer: CI"]
fn the_file_manager_gets_the_folders() {
    // Before there is one: an answer at once, not after the timeout.
    let start = Instant::now();
    let paths = [PathBuf::from("/tmp/uma pasta/ção")];
    let nobody = ask_file_manager("ShowItems", uris(&paths), start + TIMEOUT);
    assert_eq!(nobody, Answer::NoService);
    println!("live_ci: no file manager, known in {:?}", start.elapsed());

    let heard = fake_file_manager();
    let plan = RevealPlan {
        open_folders: vec!["/home/x/.cache".into()],
        select: vec![paths[0].clone(), "/tmp/b".into()],
    };
    assert!(show(&plan));
    let call = |method: &str, uris: &[&str]| -> Call {
        let uris = uris.iter().map(|u| (*u).to_owned()).collect();
        (method.to_owned(), uris)
    };
    let items = ["file:///tmp/uma%20pasta/%C3%A7%C3%A3o", "file:///tmp/b"];
    assert_eq!(heard.try_recv(), Ok(call("ShowItems", &items)));
    let folders = ["file:///home/x/.cache"];
    assert_eq!(heard.try_recv(), Ok(call("ShowFolders", &folders)));
    // The trash goes there by its address, not as a folder.
    let trash = Path::new("/home/x/.local/share/Trash");
    let plan = RevealPlan {
        open_folders: vec![],
        select: vec![trash.into()],
    };
    assert!(show_with(&plan, Some(trash)));
    assert_eq!(heard.try_recv(), Ok(call("ShowFolders", &["trash:///"])));
    assert!(heard.try_recv().is_err());
    // Too late is not "nobody there": no second window.
    let late = ask_file_manager("ShowItems", uris(&paths), Instant::now());
    assert_eq!(late, Answer::TooLate);
}

/// The way of the real launches, with a program that writes a file where it runs.
#[test]
#[ignore = "real computer: CI"]
fn a_program_starts_in_the_given_folder() {
    let home = Fixture::new("start");
    let started = launch_in(&home.0, || {
        let flags = gio::AppInfoCreateFlags::NONE;
        let app = gio::AppInfo::create_from_commandline("touch here", None, flags).unwrap();
        start(&app)
    });
    assert!(started);
    let there = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        home.at("here").exists()
    });
    assert!(there);
}

#[test]
#[ignore = "real computer: CI"]
fn tools_of_this_computer() {
    let start = Instant::now();
    let programs = gio::AppInfo::all().len();
    println!(
        "live_ci: {:?} among {programs} programs, in {:?}",
        detect(),
        start.elapsed()
    );
    // The variables really reach the launch context.
    let backend = context().environment();
    assert!(
        !backend
            .iter()
            .any(|v| v.to_string_lossy().starts_with("GDK_BACKEND="))
    );
    assert!(
        backend
            .iter()
            .any(|v| v.to_string_lossy().starts_with("PATH="))
    );
}
