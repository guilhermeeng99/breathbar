//! AC-6 on Linux: what ends together. One process can hold up two programs, and
//! one program can have processes that no parent leads to.

use super::*;

const STEAM: &str = "/home/u/.local/share/Steam";
/// Terminals, as the kernel numbers them.
const PTS: [i32; 2] = [34817, 34818];

impl Desk {
    /// The pids of the system row that are not there on every desktop.
    fn system(&self) -> BTreeSet<i32> {
        let places = self.places().into_iter();
        let system = places.filter(|(pid, place)| *pid != USER && *place == Place::System);
        system.map(|(pid, _)| pid).collect()
    }
}

/// The second `bwrap` is the first process of the sandbox. Ended by force it takes
/// the game with it, although the person ended Steam.
#[test]
fn steam_in_a_flatpak() {
    let mut desk = desk(&[("com.valvesoftware.Steam", "")]);
    let unit = app_unit("app-flatpak-com.valvesoftware.Steam-123.scope");
    desk.add(10, USER, "/usr/bin/bwrap", &unit);
    desk.add(11, 10, "/usr/bin/bwrap", &unit);
    desk.add(12, 11, "/usr/bin/python3.11", &unit)
        .named("steam-wrapper");
    desk.add(13, 12, "/usr/bin/bash", &unit);
    let steam = format!("{STEAM}/ubuntu12_32/steam");
    desk.add(14, 13, &steam, &unit);
    let helper = format!("{STEAM}/ubuntu12_64/steamwebhelper");
    desk.add(15, 14, &helper, &unit).window();
    desk.add(20, 14, "/usr/bin/bash", &unit).named("sh");
    desk.add(21, 20, &format!("{STEAM}/ubuntu12_32/reaper"), &unit);
    let game = format!("{STEAM}/steamapps/common/Hollow/hollow");
    desk.add(22, 21, &game, &unit).window();
    assert_eq!(desk.system(), [11].into());
    desk.check(&[
        "com.valvesoftware.steam: 10 12 13 14 15, asks 15",
        &format!("exe:{game}: 20 21 22, asks 22"),
    ]);
}

/// Steam shows its windows from a container that a script starts.
#[test]
fn the_windows_of_steam() {
    let mut desk = desk(&[("steam", "/usr/games/steam")]);
    let unit = gnome("steam", 10);
    desk.add(10, USER, "/usr/bin/bash", &unit).named("steam.sh");
    desk.add(11, 10, &format!("{STEAM}/ubuntu12_32/steam"), &unit);
    desk.add(12, 11, "/usr/bin/bash", &unit)
        .named("steamwebhelper.sh");
    let tools = "libexec/steam-runtime-tools-0";
    let sniper = format!("{STEAM}/ubuntu12_64/steam-runtime-sniper/pressure-vessel");
    desk.add(13, 12, &format!("{sniper}/{tools}/srt-bwrap"), &unit);
    let inside = format!("/usr/lib/pressure-vessel/from-host/{tools}/pv-adverb");
    desk.add(14, 13, &inside, &unit);
    let helper = format!("{STEAM}/ubuntu12_64/steamwebhelper");
    desk.add(15, 14, &helper, &unit).window();
    desk.add(16, 15, &helper, &unit).refused();
    desk.check(&["steam: 10 11 12 13 14 15 16, asks 15"]);
}

/// A game can open a page of Steam. What looks after the game is still no part of
/// Steam.
#[test]
fn a_game_that_calls_steam() {
    let mut desk = desk(&[("steam", "/usr/games/steam")]);
    let unit = gnome("steam", 10);
    let steam = format!("{STEAM}/ubuntu12_32/steam");
    desk.add(10, USER, &steam, &unit);
    desk.add(11, 10, &format!("{STEAM}/ubuntu12_32/reaper"), &unit);
    let game = format!("{STEAM}/steamapps/common/Hollow/hollow");
    desk.add(12, 11, &game, &unit).window();
    desk.add(13, 12, &steam, &unit);
    desk.check(&[&format!("exe:{game}: 11 12, asks 12"), "steam: ends 10 13"]);
}

/// Wine starts each program and service so that it loses its parent. Without its
/// services the game ends.
#[test]
fn what_wine_starts() {
    let entries = [("heroic", "/opt/Heroic/heroic")];
    let unit = gnome("heroic", 10);
    let bin = "/home/u/.config/heroic/tools/wine/GE/bin";
    let loader = format!("{bin}/wine64-preloader");
    let start = || {
        let mut desk = desk(&entries);
        desk.add(10, USER, "/opt/Heroic/heroic", &unit).window();
        desk.add(20, USER, &format!("{bin}/wineserver"), &unit);
        for (pid, name) in [(21, "services.exe"), (22, "winedevice.exe")] {
            desk.add(pid, USER, &loader, &unit).named(name);
        }
        desk
    };
    let mut one = start();
    one.add(30, USER, &loader, &unit)
        .named("Hades.exe")
        .window();
    // Of another app.
    let menu = gnome("wine", 40);
    one.add(40, USER, &loader, &menu).named("notepad++.exe");
    one.check(&[
        "heroic: 10, asks 10",
        "name:Hades.exe: 20 21 22 30, asks 30",
        "name:notepad++.exe: ends 40",
    ]);
    // Of two games, the services belong to neither.
    let mut two = start();
    two.add(30, USER, &loader, &unit).named("Hades.exe");
    two.add(31, USER, &loader, &unit).named("Other.exe");
    assert_eq!(two.system(), [20, 21, 22].into());
    two.check(&[
        "heroic: 10, asks 10",
        "name:Hades.exe: ends 30",
        "name:Other.exe: ends 31",
    ]);
    // Nor of two copies of one, of which only one shows a window.
    let mut copies = start();
    copies.add(30, USER, &loader, &unit).named("Hades.exe");
    copies
        .add(31, USER, &loader, &unit)
        .named("Hades.exe")
        .window();
    assert_eq!(copies.system(), [20, 21, 22].into());
    // Without a game they stand for themselves.
    let server = format!("exe:{bin}/wineserver: ends 20");
    start().check(&[
        "heroic: 10, asks 10",
        &server,
        "name:services.exe: ends 21",
        "name:winedevice.exe: ends 22",
    ]);
}

/// The launcher of a maker and its game run in one Wine. To end what looks after
/// both would end both.
#[test]
fn a_launcher_and_its_game() {
    let mut desk = desk(&[("net.lutris.Lutris", "/usr/games/lutris")]);
    let unit = gnome("net.lutris.Lutris", 10);
    desk.add(10, USER, PYTHON, &unit).named("lutris");
    desk.add(12, 10, PYTHON, &unit).named("lutris-wrapper");
    let loader = "/home/u/.local/share/lutris/runners/wine/ge/bin/wine64-preloader";
    for (pid, name) in [
        (13, "services.exe"),
        (14, "Battle.net.exe"),
        (15, "Wow.exe"),
    ] {
        desk.add(pid, 12, loader, &unit).named(name);
        desk.last().window = pid > 13;
    }
    let rows = [
        "name:Battle.net.exe: 14, asks 14",
        "name:Wow.exe: 15, asks 15",
        "net.lutris.lutris: ends 10",
    ];
    assert_eq!(desk.rows(), rows.map(str::to_owned).into());
    assert_eq!(desk.system(), [12, 13].into());
}

/// Lutris was closed while a game runs, and opened again. Quit of the new one must
/// not end the game through what the old one left behind.
#[test]
fn what_a_closed_launcher_left_behind() {
    let mut desk = desk(&[("net.lutris.Lutris", "/usr/games/lutris")]);
    let old = kde("net.lutris.Lutris");
    desk.add(12, USER, PYTHON, &old).named("lutris-wrapper");
    let game = "/home/u/Games/Hollow/hollow";
    desk.add(13, 12, game, &old).window();
    let new = gnome("net.lutris.Lutris", 20);
    desk.add(20, USER, PYTHON, &new).named("lutris");
    desk.check(&[
        &format!("exe:{game}: 12 13, asks 13"),
        "net.lutris.lutris: ends 20",
    ]);
}

/// A small program that brings updates starts the launcher, and that the game.
#[test]
fn a_launcher_below_its_updater() {
    let id = "minecraft-launcher";
    let mut desk = desk(&[(id, "/usr/bin/minecraft-launcher")]);
    let unit = gnome(r"minecraft\x2dlauncher", 10);
    desk.add(10, USER, "/usr/bin/minecraft-launcher", &unit);
    let launcher = "/home/u/.minecraft/launcher/minecraft-launcher";
    desk.add(11, 10, launcher, &unit).window();
    desk.add(12, 11, launcher, &unit).refused();
    let java = "/home/u/.minecraft/runtime/java-runtime-delta/linux/bin/java";
    desk.add(13, 11, java, &unit).window();
    desk.check(&[
        &format!("exe:{java}: 13, asks 13"),
        "minecraft-launcher: 10 11 12, asks 11",
    ]);
}

/// The program in the sandbox has another name than the id of the app. It is the app
/// because it runs itself again, as all programs with web pages do.
#[test]
fn heroic_in_a_flatpak() {
    let mut desk = desk(&[("com.heroicgameslauncher.hgl", "")]);
    let unit = app_unit("app-flatpak-com.heroicgameslauncher.hgl-123.scope");
    desk.add(10, USER, "/usr/bin/bwrap", &unit);
    desk.add(11, 10, "/usr/bin/bwrap", &unit);
    desk.add(12, 11, "/app/bin/zypak-helper", &unit);
    let heroic = "/app/bin/heroic/heroic";
    desk.add(13, 12, heroic, &unit).window();
    desk.add(14, 13, heroic, &unit);
    let legendary = "/app/bin/heroic/resources/bin/legendary";
    desk.add(15, 13, legendary, &unit);
    desk.add(16, 15, "/usr/bin/python3.11", &unit)
        .named("umu-run");
    let wine = "/home/u/.config/heroic/tools/proton/GE/files/bin/wine64-preloader";
    desk.add(17, 16, wine, &unit).named("Hades.exe").window();
    desk.check(&[
        "com.heroicgameslauncher.hgl: 10 12 13 14 15, asks 13",
        "name:Hades.exe: 16 17, asks 17",
    ]);
}

/// Files and an editor can show a terminal, and nobody has a list of all of them.
/// What a person starts in there is no part of the app.
#[test]
fn a_terminal_in_an_app() {
    for id in ["org.kde.dolphin", "org.new.Term"] {
        let mut desk = desk(&[(id, "/usr/bin/host")]);
        let unit = kde(id);
        desk.add(10, USER, "/usr/bin/host", &unit).window();
        desk.add(11, 10, "/usr/bin/bash", &unit).tty(PTS[0]);
        desk.add(12, 11, "/usr/bin/vim", &unit).tty(PTS[0]);
        // It left the terminal.
        desk.add(13, 11, "/home/u/dev/server", &unit);
        desk.add(14, 10, "/usr/bin/some-helper", &unit);
        desk.check(&[
            &format!("{}: 10 14, asks 10", id.to_lowercase()),
            "own:exe:/home/u/dev/server: ends 13",
            "own:exe:/usr/bin/bash: ends 11",
            "own:exe:/usr/bin/vim: ends 12",
        ]);
    }
    // Started in a terminal the app has one too, and so have its parts.
    let mut desk = desk(&[
        ("org.gnome.Terminal", "/usr/bin/gnome-terminal"),
        ("org.kde.dolphin", "/usr/bin/dolphin"),
    ]);
    let tab = with_terminal(&mut desk);
    desk.tty(PTS[0]);
    desk.add(3, 2, "/usr/bin/dolphin", &tab)
        .tty(PTS[0])
        .window();
    desk.add(4, 3, "/usr/bin/some-helper", &tab).tty(PTS[0]);
    desk.add(5, 3, "/usr/bin/bash", &tab).tty(PTS[1]);
    desk.check(&[
        "org.gnome.terminal: ends 1",
        "org.kde.dolphin: 3 4, asks 3",
        "own:exe:/usr/bin/bash: ends 2 5",
    ]);
}

/// Each game of GOG starts with a `start.sh`, and a person has such files too.
#[test]
fn the_name_of_a_script_that_many_have() {
    let game = |name: &str| format!("/home/u/GOG Games/{name}/start.sh");
    let mut desk = desk(&[
        ("gog-a", &game("A")),
        ("org.gnome.Terminal", "/usr/bin/gnome-terminal"),
    ]);
    desk.entries[0].script = true;
    let tab = with_terminal(&mut desk);
    desk.add(3, 2, "/usr/bin/bash", &tab)
        .named("start.sh")
        .tty(PTS[0]);
    desk.add(4, 3, NODE, &tab).tty(PTS[0]);
    let from_menu = |desk: &mut Desk, pid, name| {
        desk.add(pid, USER, "/usr/bin/bash", SESSION)
            .named("start.sh");
        desk.add(
            pid + 1,
            pid,
            &format!("/home/u/GOG Games/{name}/g"),
            SESSION,
        );
    };
    from_menu(&mut desk, 10, "A");
    let own = [
        "org.gnome.terminal: ends 1",
        "own:exe:/usr/bin/bash: ends 2",
        "own:exe:/usr/bin/node: ends 4",
    ];
    let one = ["gog-a: ends 10 11", "own:name:start.sh: ends 3"];
    desk.check(&[&one[..], &own].concat());
    // With a second game the name says nothing.
    desk.entries.push(entry("gog-b", &game("B")));
    desk.entries[2].script = true;
    from_menu(&mut desk, 20, "B");
    let two = [
        "gog-a: ends 11",
        "gog-b: ends 21",
        "name:10:start.sh: ends 10",
        "name:20:start.sh: ends 20",
        "own:name:start.sh: ends 3",
    ];
    desk.check(&[&two[..], &own].concat());
}

/// To end a virtual machine is to pull its plug.
#[test]
fn two_virtual_machines() {
    let mut desk = desk(&[("org.gnome.Boxes", "/usr/bin/gnome-boxes")]);
    let unit = gnome("org.gnome.Boxes", 10);
    let qemu = "/usr/bin/qemu-system-x86_64";
    desk.add(10, USER, "/usr/bin/gnome-boxes", &unit).window();
    desk.add(11, USER, qemu, &unit);
    desk.add(12, USER, qemu, &unit);
    desk.check(&[
        &format!("exe:11:{qemu}: ends 11"),
        &format!("exe:12:{qemu}: ends 12"),
        "org.gnome.boxes: 10, asks 10",
    ]);
}

/// One app with many parts, its virtual machine among them.
#[test]
fn docker_desktop() {
    let folder = "/opt/docker-desktop";
    let mut desk = desk(&[("docker-desktop", "/opt/docker-desktop/bin/docker-desktop")]);
    let unit = app_unit("docker-desktop.service");
    let backend = format!("{folder}/bin/com.docker.backend");
    desk.add(10, USER, &backend, &unit);
    desk.add(11, 10, &backend, &unit);
    desk.add(12, 11, &format!("{folder}/bin/qemu-system-x86_64"), &unit);
    let window = format!("{folder}/Docker Desktop");
    desk.add(13, 11, &window, &unit).window();
    desk.add(14, 13, &window, &unit).refused();
    desk.check(&["docker-desktop: 10 11 12 13 14, asks 13"]);
}
