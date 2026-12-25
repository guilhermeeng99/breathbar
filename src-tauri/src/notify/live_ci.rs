//! What the desktop really gets (SPEC-0035 §3.1), on a session bus with a small
//! notification server of the test's own. The CI computer has no desktop, so only
//! the look of a notification stays open.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use gio::glib::{self, Variant};
use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri_plugin_notification::NotificationExt;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const XML: &str = r#"<node><interface name="org.freedesktop.Notifications">
  <method name="Notify">
    <arg type="s" direction="in"/><arg type="u" direction="in"/>
    <arg type="s" direction="in"/><arg type="s" direction="in"/>
    <arg type="s" direction="in"/><arg type="as" direction="in"/>
    <arg type="a{sv}" direction="in"/><arg type="i" direction="in"/>
    <arg type="u" direction="out"/>
  </method>
</interface></node>"#;

/// `None` once the server has its name, then the arguments of each `Notify`.
type Seen = Option<Variant>;

/// Answers each `Notify` and soon reports a click on it. Ends with the test.
fn serve(seen: &Sender<Seen>) {
    let context = glib::MainContext::new();
    let run = context.with_thread_default(|| {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        let node = gio::DBusNodeInfo::for_xml(XML).unwrap();
        let interface = node.lookup_interface(NAME).unwrap();
        let calls = seen.clone();
        bus.register_object(PATH, &interface)
            .method_call(move |bus, _, _, _, _, arguments, invocation| {
                invocation.return_value(Some(&(7_u32,).into()));
                // Nobody clicks before the program has read the answer.
                std::thread::sleep(Duration::from_millis(500));
                let click = (7_u32, "default").into();
                bus.emit_signal(None, PATH, NAME, "ActionInvoked", Some(&click))
                    .unwrap();
                calls.send(Some(arguments)).unwrap();
            })
            .build()
            .unwrap();
        let ready = seen.clone();
        gio::bus_own_name_on_connection(
            &bus,
            NAME,
            gio::BusNameOwnerFlags::REPLACE,
            move |_, _| ready.send(None).unwrap(),
            |_, name| println!("notify: could not own {name}"),
        );
        glib::MainLoop::new(Some(&context), false).run();
    });
    run.unwrap();
}

#[test]
#[ignore = "real computer: CI"]
fn the_desktop_gets_our_name_and_icon_and_a_click_comes_back() {
    const WAIT: Duration = Duration::from_secs(10);
    let (seen, server) = mpsc::channel();
    std::thread::spawn(move || serve(&seen));
    assert_eq!(
        server.recv_timeout(WAIT),
        Ok(None),
        "a session bus is needed"
    );

    let app = mock_builder()
        .plugin(tauri_plugin_notification::init())
        .build(mock_context(noop_assets()))
        .unwrap();
    let (tap, taps) = mpsc::channel();
    app.notification()
        .on_action(move |a| tap.send(a.action_id().to_owned()).unwrap())
        .unwrap();
    // As `deliver` does.
    let builder = app.notification().builder();
    builder.title("Title").body("Body").show().unwrap();

    let arguments = server.recv_timeout(WAIT).unwrap().unwrap();
    println!("notify: the desktop got {arguments}");
    let text = |i| arguments.child_value(i).get::<String>().unwrap();
    // In the package the program is `breathbar`; here it is the test's.
    let exe = std::env::current_exe().unwrap();
    let program = exe.file_name().unwrap().to_str().unwrap();
    assert_eq!(text(0), program, "the sender");
    assert_eq!(text(2), program, "the icon");
    assert_eq!((text(3), text(4)), ("Title".into(), "Body".into()));
    let hints = arguments.child_value(6).print(false);
    for sound in ["sound-file", "sound-name"] {
        assert!(!hints.contains(sound), "we ask for no sound: {hints}");
    }
    assert_eq!(taps.recv_timeout(WAIT), Ok("tap".to_owned()));
}
