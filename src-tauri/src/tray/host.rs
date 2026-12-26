//! PURE: what is known about the tray of a Linux desktop, and what follows from
//! it (SPEC-0033 §3.6, §3.7). `host_linux` asks the questions.

/// The program that shows the icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// None is there. An icon made now waits for one by itself.
    Missing,
    /// It is there and does not answer. Making the icon would wait for it, on
    /// the main thread and without a limit.
    Silent,
    Answers,
}

#[derive(Clone, Copy, Debug)]
pub struct Tray {
    host: Host,
    /// Our icon exists.
    icon: bool,
    /// A second start of the program finds this one. `None`: could not be asked.
    found: Option<bool>,
}

impl Tray {
    pub const NEW: Tray = Tray {
        host: Host::Missing,
        icon: false,
        found: None,
    };

    /// Whether to make the icon now. After a failure, news of the host is a new
    /// chance.
    pub fn heard(&mut self, host: Host) -> bool {
        self.host = host;
        !self.icon && host != Host::Silent
    }

    pub fn icon_made(&mut self, made: bool) {
        self.icon = made;
    }

    pub fn set_found(&mut self, found: Option<bool>) {
        self.found = found;
    }

    /// Whether the user can reach the icon.
    pub fn present(&self) -> bool {
        self.icon && self.host == Host::Answers
    }

    /// Whether nobody could bring back a hidden panel: no icon, and a second
    /// start would not find this copy. Never on a guess.
    pub fn alone(&self) -> bool {
        !self.icon && self.found == Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start does what `host_linux` does, for an icon that can be made or not.
    fn hear(tray: &mut Tray, host: Host, can_be_made: bool) -> bool {
        let make = tray.heard(host);
        if make {
            tray.icon_made(can_be_made);
        }
        make
    }

    #[test]
    fn a_silent_host_does_not_hold_the_start() {
        let mut t = Tray::NEW;
        assert!(!hear(&mut t, Host::Silent, true), "it would wait for it");
        assert!(!t.present());
        assert!(hear(&mut t, Host::Answers, true), "later, when it answers");
        assert!(t.present());
        // Once is enough: the icon follows the hosts by itself.
        for host in [Host::Missing, Host::Answers, Host::Silent, Host::Answers] {
            assert!(!hear(&mut t, host, true));
            assert_eq!(t.present(), host == Host::Answers);
        }
    }

    #[test]
    fn a_host_that_starts_later_shows_the_icon() {
        let mut t = Tray::NEW;
        assert!(hear(&mut t, Host::Missing, true));
        assert!(!t.present());
        assert!(!hear(&mut t, Host::Answers, true));
        assert!(t.present());
    }

    /// A host without our icon is no tray; its next start is a new chance.
    #[test]
    fn a_host_alone_is_not_our_icon() {
        let mut t = Tray::NEW;
        assert!(hear(&mut t, Host::Answers, false));
        assert!(!t.present());
        assert!(hear(&mut t, Host::Missing, false));
        assert!(hear(&mut t, Host::Answers, false), "tries again");
        assert!(!t.present(), "and it failed again");
        assert!(hear(&mut t, Host::Answers, true));
        assert!(t.present());
    }

    #[test]
    fn alone_only_when_it_is_known() {
        for (host, icon, found, alone) in [
            // No session bus.
            (Host::Missing, false, Some(false), true),
            // A bus, and a desktop without icons: a second start finds us.
            (Host::Missing, false, Some(true), false),
            (Host::Missing, true, Some(true), false),
            // Not known is not "no".
            (Host::Missing, false, None, false),
            (Host::Silent, false, None, false),
            // The icon was made, so there is a bus where the plugin looks too.
            (Host::Missing, true, Some(false), false),
            (Host::Answers, true, Some(false), false),
            // The host refused the icon, and another start does not find us.
            (Host::Answers, false, Some(false), true),
            (Host::Answers, false, Some(true), false),
        ] {
            let mut tray = Tray::NEW;
            tray.set_found(found);
            tray.heard(host);
            tray.icon_made(icon);
            assert_eq!(tray.alone(), alone, "{host:?} {icon} {found:?}");
        }
    }
}
