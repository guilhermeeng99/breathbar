//! What the WebViews see of the updater (SPEC-0022 §3.5): `UpdateStatus`,
//! sent by `get_update_status` and the `update:changed` event, and the error
//! of `check_for_updates` / `apply_update`.

use serde::Serialize;

/// Why updates are off in this run (§3.3). Each maps to a string (§3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// Not inside `*.app/Contents/MacOS/` (`bun tauri dev`, `cargo run`).
    NotBundled,
    /// Run in place from a quarantined download (`/AppTranslocation/`).
    Translocated,
    /// A debug build without `BREATHBAR_UPDATER_ENDPOINT`.
    DevBuild,
    /// No minisign public key (every build before SPEC-0021's owner run).
    NoKey,
}

/// How the last check ended, while `Idle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LastResult {
    UpToDate,
    Failed,
}

/// The published state (§3.4 state diagram).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateStatus {
    Unavailable {
        why: Why,
    },
    Idle {
        last: Option<LastResult>,
    },
    Checking,
    Downloading {
        version: String,
    },
    Ready {
        version: String,
        install_error: bool,
    },
    Installing {
        version: String,
    },
}

/// `UpdateStatus` plus a sequence number, the payload of `get_update_status`
/// and `update:changed` (flattened: `{"seq":3,"state":"ready",...}`).
/// `publish` bumps `seq` on every transition, so a WebView can drop a command
/// reply that lost the race with a newer event (code review, §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stamped {
    pub seq: u64,
    #[serde(flatten)]
    pub status: UpdateStatus,
}

impl Stamped {
    pub fn initial(status: UpdateStatus) -> Self {
        Stamped { seq: 0, status }
    }

    /// The next stamp: `seq + 1` with the new status; returns a copy.
    pub fn advance(&mut self, status: UpdateStatus) -> Self {
        self.seq += 1;
        self.status = status;
        self.clone()
    }
}

/// The error of `check_for_updates` and `apply_update`: `"notReady"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateError {
    NotReady,
}

/// The kind of a failed plugin call (§3.4). Only the kind is logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SrcErr {
    Network,
    NotFound,
    Signature,
    Target,
    Install,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_for_the_frontend() {
        let json = |s: &UpdateStatus| serde_json::to_string(s).unwrap();
        assert_eq!(
            json(&UpdateStatus::Unavailable { why: Why::NoKey }),
            r#"{"state":"unavailable","why":"noKey"}"#
        );
        assert_eq!(
            json(&UpdateStatus::Idle { last: None }),
            r#"{"state":"idle","last":null}"#
        );
        assert_eq!(
            json(&UpdateStatus::Idle {
                last: Some(LastResult::UpToDate)
            }),
            r#"{"state":"idle","last":"upToDate"}"#
        );
        assert_eq!(json(&UpdateStatus::Checking), r#"{"state":"checking"}"#);
        assert_eq!(
            json(&UpdateStatus::Ready {
                version: "1.0.1".into(),
                install_error: true
            }),
            r#"{"state":"ready","version":"1.0.1","installError":true}"#
        );
        assert_eq!(
            serde_json::to_string(&UpdateError::NotReady).unwrap(),
            r#""notReady""#
        );
        let mut stamped = Stamped::initial(UpdateStatus::Checking);
        assert_eq!(
            serde_json::to_string(&stamped).unwrap(),
            r#"{"seq":0,"state":"checking"}"#
        );
        let next = stamped.advance(UpdateStatus::Downloading {
            version: "1.0.1".into(),
        });
        assert_eq!(next, stamped);
        assert_eq!(
            serde_json::to_string(&next).unwrap(),
            r#"{"seq":1,"state":"downloading","version":"1.0.1"}"#
        );
        for (why, s) in [
            (Why::NotBundled, "notBundled"),
            (Why::Translocated, "translocated"),
            (Why::DevBuild, "devBuild"),
        ] {
            assert_eq!(serde_json::to_string(&why).unwrap(), format!("\"{s}\""));
        }
    }
}
