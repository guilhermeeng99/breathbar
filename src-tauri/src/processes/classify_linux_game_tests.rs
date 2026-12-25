//! AC-6 on Linux: games are no part of the program that starts them, and what
//! looks after a game goes with the game.

use super::*;

const STEAM: &str = "/home/u/.local/share/Steam";

/// `lutris-wrapper` ends the game when it is ended, so it belongs to the game.
/// Only the game has a window that is known: it runs through XWayland.
#[test]
fn lutris() {
    let entries = [("net.lutris.Lutris", "/usr/games/lutris")];
    let unit = gnome("net.lutris.Lutris", 10);
    let start = || {
        let mut desk = desk(&entries);
        desk.add(10, USER, PYTHON, &unit).named("lutris");
        desk.add(11, 10, "/usr/bin/some-tool", &unit);
        desk.add(12, 10, PYTHON, &unit).named("lutris-wrapper");
        desk
    };
    let mut native = start();
    let game = "/home/u/Games/Hollow/hollow";
    native.add(13, 12, game, &unit).window();
    native.check(&[
        &format!("exe:{game}: 12 13, asks 13"),
        "net.lutris.lutris: ends 10 11",
    ]);
    // A game of Windows. `lutris-wrapper` takes in what loses its parent.
    let mut wine = start();
    let bin = "/home/u/.local/share/lutris/runners/wine/wine-ge-8-26-x86_64/bin";
    let loader = format!("{bin}/wine64-preloader");
    wine.add(13, 12, &format!("{bin}/wineserver"), &unit);
    wine.add(14, 12, &loader, &unit).named("services.exe");
    wine.add(15, 12, &loader, &unit).named("winedevice.exe");
    wine.add(16, 12, &loader, &unit).named("Hades.exe").window();
    wine.check(&[
        "name:Hades.exe: 12 13 14 15 16, asks 16",
        "net.lutris.lutris: ends 10 11",
    ]);
    assert_eq!(wine.row(13).name, "Hades.exe");
}

/// Minecraft is a Java program, also with the Java that the launcher brings.
#[test]
fn prism_launcher() {
    let id = "org.prismlauncher.PrismLauncher";
    let launcher = "/usr/bin/prismlauncher";
    for java in [
        "/usr/lib/jvm/java-21-openjdk-amd64/bin/java",
        "/home/u/.local/share/PrismLauncher/java/java-runtime-delta/bin/java",
    ] {
        let mut desk = desk(&[(id, launcher)]);
        let unit = gnome(id, 10);
        desk.add(10, USER, launcher, &unit);
        desk.add(11, 10, java, &unit).window();
        desk.check(&[
            &format!("exe:{java}: 11, asks 11"),
            "org.prismlauncher.prismlauncher: ends 10",
        ]);
    }
    let mut desk = desk(&[(id, "")]);
    let unit = app_unit(&format!("app-flatpak-{id}-1234.scope"));
    desk.add(10, USER, "/usr/bin/bwrap", &unit);
    desk.add(11, 10, "/usr/bin/bwrap", &unit);
    desk.add(12, 11, "/app/bin/prismlauncher", &unit);
    desk.add(13, 12, "/app/jdk/21/bin/java", &unit);
    desk.add(14, 10, "/usr/bin/xdg-dbus-proxy", &unit);
    desk.check(&[
        "exe:/app/jdk/21/bin/java: ends 13",
        "org.prismlauncher.prismlauncher: ends 10 11 12 14",
    ]);
}

/// A launcher in a Flatpak has the games in its sandbox too.
#[test]
fn games_of_a_flatpak() {
    let id = "com.usebottles.bottles";
    let mut desk = desk(&[(id, "")]);
    let unit = app_unit(&format!("app-flatpak-{id}-1234.scope"));
    desk.add(10, USER, "/usr/bin/bwrap", &unit);
    desk.add(11, 10, "/usr/bin/bwrap", &unit);
    desk.add(12, 11, "/usr/bin/python3.12", &unit);
    desk.add(13, 12, "/usr/bin/bash", &unit).named("sh");
    let runner = "/home/u/.var/app/com.usebottles.bottles/data/bottles/runners/soda";
    let loader = format!("{runner}/bin/wine64-preloader");
    desk.add(14, 13, &loader, &unit).named("Hades.exe").window();
    // A game for Linux, in the person's own files.
    desk.add(16, 12, "/home/u/Games/Hollow/hollow", &unit);
    // Its parent has ended, so the sandbox is above it.
    desk.add(15, 11, &loader, &unit).named("services.exe");
    desk.check(&[
        "com.usebottles.bottles: ends 10 11 12",
        "exe:/home/u/Games/Hollow/hollow: ends 16",
        "name:Hades.exe: 13 14, asks 14",
        "name:services.exe: ends 15",
    ]);
}

/// The launcher as its makers pack it for a home folder, with its own Java.
#[test]
fn prism_launcher_in_a_home_folder() {
    let folder = "/home/u/PrismLauncher";
    let mut desk = desk(&[("prism", &format!("{folder}/PrismLauncher"))]);
    desk.entries[0].script = true;
    desk.add(10, USER, "/usr/bin/bash", SESSION)
        .named("PrismLauncher");
    desk.add(11, 10, &format!("{folder}/bin/prismlauncher"), SESSION);
    let java = format!("{folder}/java/delta/bin/java");
    desk.add(12, 11, &java, SESSION);
    desk.add(13, 12, &java, SESSION);
    desk.check(&[&format!("exe:{java}: ends 12 13"), "prism: ends 10 11"]);
    // An editor in Java: here a script starts it, and it is the app.
    let mut desk = super::desk(&[("netbeans", "/opt/netbeans/bin/netbeans")]);
    desk.entries[0].script = true;
    desk.add(10, USER, "/usr/bin/bash", SESSION)
        .named("netbeans");
    desk.add(11, 10, "/opt/netbeans/jdk/bin/java", SESSION)
        .window();
    desk.check(&["netbeans: 10 11, asks 11"]);
}

/// Steam alone, with its window or hidden near the clock.
fn steam(unit: &str) -> Desk {
    let mut desk = desk(&[("steam", "/usr/games/steam")]);
    desk.add(10, USER, "/usr/bin/bash", unit).named("steam.sh");
    desk.add(11, 10, &format!("{STEAM}/ubuntu12_32/steam"), unit);
    let helper = format!("{STEAM}/ubuntu12_64/steamwebhelper");
    desk.add(12, 11, &helper, unit);
    desk.add(13, 12, &helper, unit).refused();
    desk.add(
        14,
        11,
        &format!("{STEAM}/ubuntu12_64/fossilize_replay"),
        unit,
    );
    desk
}

#[test]
fn steam_and_its_games() {
    let unit = gnome("steam", 10);
    let ends_steam = "steam: ends 10 11 12 13 14";
    steam(&unit).check(&[ends_steam]);
    // A tool of Steam's own, through a shell, and a game that is only starting.
    let mut starting = steam(&unit);
    starting.add(15, 11, "/usr/bin/dash", &unit).named("sh");
    let query = format!("{STEAM}/ubuntu12_64/gldriverquery");
    starting.add(16, 15, &query, &unit);
    let reaper = format!("{STEAM}/ubuntu12_32/reaper");
    starting.add(20, 11, "/usr/bin/dash", &unit).named("sh");
    starting.add(21, 20, &reaper, &unit);
    starting.check(&[
        &format!("exe:{reaper}: ends 20 21"),
        &format!("{ends_steam} 15 16"),
    ]);
    let mut shown = steam(&unit);
    shown
        .procs
        .iter_mut()
        .find(|p| p.facts.pid == 12)
        .unwrap()
        .facts
        .window = true;
    shown.check(&["steam: 10 11 12 13 14, asks 12"]);

    // A game for Linux, with the one that tells Steam when it has ended.
    let game = format!("{STEAM}/steamapps/common/Hollow Knight");
    let mut native = steam(&unit);
    native.add(20, 11, "/usr/bin/dash", &unit).named("sh");
    native.add(21, 20, &reaper, &unit);
    let wrapper = format!("{STEAM}/ubuntu12_32/steam-launch-wrapper");
    native.add(22, 21, &wrapper, &unit);
    native.add(23, 22, "/usr/bin/bash", &unit).named("run.sh");
    native
        .add(24, 23, &format!("{game}/hollow"), &unit)
        .window();
    native.add(25, 24, &format!("{game}/bin/report"), &unit);
    // It belongs to the game, although the script has started it.
    native.add(26, 23, &format!("{game}/crash_handler"), &unit);
    native.check(&[
        ends_steam,
        &format!("exe:{game}/hollow: 20 21 22 23 24 25 26, asks 24"),
    ]);

    // A game for Windows in Valve's Proton, and in one that the person added.
    for tool in [
        format!("{STEAM}/steamapps/common/Proton 9.0 (Beta)"),
        format!("{STEAM}/compatibilitytools.d/GE-Proton9-20"),
        "/usr/share/steam/compatibilitytools.d/proton-ge-custom".to_owned(),
    ] {
        let mut proton = steam(&unit);
        proton.add(21, 11, &reaper, &unit);
        proton.add(22, 21, &wrapper, &unit);
        let runtime = format!("{STEAM}/steamapps/common/SteamLinuxRuntime_sniper");
        let tools = format!("{runtime}/pressure-vessel/libexec/steam-runtime-tools-0");
        proton.add(23, 22, &format!("{tools}/srt-bwrap"), &unit);
        proton.add(24, 23, &format!("{tools}/pv-adverb"), &unit);
        proton
            .add(25, 24, "/usr/bin/python3.9", &unit)
            .named("python3");
        let bin = format!("{tool}/files/bin");
        let loader = format!("{bin}/wine64-preloader");
        proton.add(26, 24, &format!("{bin}/wineserver"), &unit);
        proton.add(27, 25, &loader, &unit).named("steam.exe");
        proton.add(28, 24, &loader, &unit).named("services.exe");
        proton
            .add(29, 24, &loader, &unit)
            .named("explorer.exe")
            .window();
        proton
            .add(30, 24, &loader, &unit)
            .named("Hades.exe")
            .window();
        proton.check(&[
            ends_steam,
            "name:Hades.exe: 21 22 23 24 25 26 27 28 29 30, asks 29 30",
        ]);
    }
}
