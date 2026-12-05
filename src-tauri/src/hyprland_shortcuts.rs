//! Runtime Hyprland shortcuts. The compositor keeps its own config.

use serde::Serialize;
use std::{env, path::PathBuf};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub visible: bool,
    pub active_session: bool,
    pub supported: bool,
    pub installed: bool,
    pub path: Option<PathBuf>,
    pub backup_path: Option<PathBuf>,
    pub message: String,
}

fn desktop_identifies_hyprland(value: &str) -> bool {
    value
        .split(|character: char| character == ':' || character == ';' || character.is_whitespace())
        .any(|desktop| desktop.eq_ignore_ascii_case("hyprland"))
}

fn active_hyprland_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|value| !value.is_empty()) {
            return true;
        }
        return ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
            .into_iter()
            .filter_map(|name| env::var(name).ok())
            .any(|value| desktop_identifies_hyprland(&value));
    }

    #[cfg(not(target_os = "linux"))]
    false
}

pub fn status() -> SetupStatus {
    let active_session = active_hyprland_session();
    let note = crate::hyprland_ipc::status_note();
    SetupStatus {
        visible: active_session,
        active_session,
        supported: active_session,
        installed: note.installed,
        path: None,
        backup_path: None,
        message: if active_session {
            note.message
        } else {
            String::new()
        },
    }
}

pub fn install() -> Result<SetupStatus, String> {
    Ok(status())
}

pub fn remove() -> Result<SetupStatus, String> {
    Ok(status())
}

pub(crate) fn sync_running(running: bool, pids: &[u32], extras: &[(String, String)]) {
    crate::hyprland_ipc::sync_running(running, pids, extras);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_detection_matches_hyprland_session_names_without_os_false_positives() {
        assert!(desktop_identifies_hyprland("Hyprland"));
        assert!(desktop_identifies_hyprland("omarchy:Hyprland"));
        assert!(desktop_identifies_hyprland("GNOME;Hyprland"));
        assert!(!desktop_identifies_hyprland("GNOME"));
        assert!(!desktop_identifies_hyprland("NotHyprland"));
    }

    #[test]
    fn managed_shortcuts_use_the_same_portal_ids_as_the_runtime() {
        let ids: Vec<_> = crate::hyprland_ipc::planned_chords()
            .into_iter()
            .map(|chord| chord.portal_id)
            .collect();
        assert_eq!(ids[0], "sshot");
        assert_eq!(ids[1], "record");
        assert_eq!(ids[4], "wiki");
        assert_eq!(ids[8], "newAqw");
        assert_eq!(ids[9], "dragon");
    }
}
