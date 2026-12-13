// SPDX-License-Identifier: GPL-3.0-only
//! Resolve capabilities once during setup. Recording uses the saved plan.
use serde::{Deserialize, Serialize};
use std::{os::unix::fs::PermissionsExt, path::Path};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Capture {
    #[default]
    PipeWire,
    PulseAudio,
    Alsa,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Clipboard {
    #[default]
    Wayland,
    Xclip,
    Xsel,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Shortcut {
    #[default]
    Portal,
    X11,
    External,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Startup {
    #[default]
    Systemd,
    Autostart,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub audio: Capture,
    pub clipboard: Clipboard,
    pub shortcut: Shortcut,
    pub startup: Startup,
}

pub fn available(tool: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|path| {
            path.join(tool)
                .metadata()
                .is_ok_and(|info| info.is_file() && info.permissions().mode() & 0o111 != 0)
        })
    })
}
pub fn detect() -> Plan {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let x11 = !wayland && std::env::var_os("DISPLAY").is_some();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let external = desktop
        .split(':')
        .any(|part| matches!(part, "sway" | "hyprland" | "river" | "dwl"));
    let systemd = std::env::var_os("XDG_RUNTIME_DIR")
        .is_some_and(|root| Path::new(&root).join("systemd/private").exists())
        && available("systemctl");
    select(wayland, x11, external, systemd, available)
}
fn select(
    wayland: bool,
    x11: bool,
    external: bool,
    systemd: bool,
    has: impl Fn(&str) -> bool,
) -> Plan {
    Plan {
        audio: if has("pw-record") {
            Capture::PipeWire
        } else if has("parec") {
            Capture::PulseAudio
        } else {
            Capture::Alsa
        },
        clipboard: if wayland {
            Clipboard::Wayland
        } else if has("xclip") {
            Clipboard::Xclip
        } else {
            Clipboard::Xsel
        },
        shortcut: if x11 {
            Shortcut::X11
        } else if external {
            Shortcut::External
        } else {
            Shortcut::Portal
        },
        startup: if systemd {
            Startup::Systemd
        } else {
            Startup::Autostart
        },
    }
}
impl Plan {
    pub fn audio_tool(self) -> &'static str {
        match self.audio {
            Capture::PipeWire => "pw-record",
            Capture::PulseAudio => "parec",
            Capture::Alsa => "arecord",
        }
    }
    pub fn clipboard_tool(self) -> &'static str {
        match self.clipboard {
            Clipboard::Wayland => "wl-copy",
            Clipboard::Xclip => "xclip",
            Clipboard::Xsel => "xsel",
        }
    }
}

/// Allowlisted package suggestions only. Never execute a package manager.
pub fn install_hint(release: &str, tools: &[&str]) -> Option<String> {
    let ids: Vec<_> = release
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| matches!(*key, "ID" | "ID_LIKE"))
        .flat_map(|(_, value)| value.trim_matches('"').split_whitespace())
        .collect();
    let family = if ids
        .iter()
        .any(|id| matches!(*id, "fedora" | "rhel" | "centos" | "rocky" | "almalinux"))
    {
        "fedora"
    } else if ids.contains(&"arch") {
        "arch"
    } else if ids.iter().any(|id| matches!(*id, "debian" | "ubuntu")) {
        "debian"
    } else if ids.iter().any(|id| id.contains("suse")) {
        "suse"
    } else if ids.contains(&"alpine") {
        "alpine"
    } else {
        return None;
    };
    let mut packages = Vec::new();
    for tool in tools {
        let package = match (*tool, family) {
            ("pw-record" | "pw-play", "fedora") => "pipewire-utils",
            ("pw-record" | "pw-play", "arch") => "pipewire-audio",
            ("pw-record" | "pw-play", "debian") => "pipewire-bin",
            ("pw-record" | "pw-play", _) => "pipewire-tools",
            ("parec" | "paplay", "debian" | "fedora") => "pulseaudio-utils",
            ("parec" | "paplay", _) => "pulseaudio",
            ("arecord" | "aplay", _) => "alsa-utils",
            ("wl-copy", _) => "wl-clipboard",
            ("xclip", _) => "xclip",
            ("xsel", _) => "xsel",
            ("wpctl", _) => "wireplumber",
            ("notify-send", "debian") => "libnotify-bin",
            ("notify-send", "suse") => "libnotify-tools",
            ("notify-send", _) => "libnotify",
            ("KDE portal backend", _) => "xdg-desktop-portal-kde",
            _ => continue,
        };
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    if packages.is_empty() {
        return None;
    }
    let command = match family {
        "fedora" => "sudo dnf install",
        "arch" => "sudo pacman -S --needed",
        "debian" => "sudo apt install",
        "suse" => "sudo zypper install",
        _ => "sudo apk add",
    };
    Some(format!("{command} {}", packages.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_plans_do_not_depend_on_distribution_or_desktop_names() {
        let pipewire = |name: &str| ["pw-record", "wl-copy", "xclip"].contains(&name);
        assert_eq!(select(true, false, false, true, pipewire), Plan::default());
        let x11 = select(false, true, false, false, |name| {
            ["parec", "xsel"].contains(&name)
        });
        assert_eq!(x11.audio, Capture::PulseAudio);
        assert_eq!(x11.clipboard, Clipboard::Xsel);
        assert_eq!(x11.shortcut, Shortcut::X11);
        assert_eq!(x11.startup, Startup::Autostart);
        assert_eq!(
            select(true, false, true, false, pipewire).shortcut,
            Shortcut::External
        );
    }
    #[test]
    fn package_commands_are_allowlisted_and_never_include_arbitrary_input() {
        assert_eq!(
            install_hint("ID=ubuntu\nID_LIKE=debian", &["pw-record", "notify-send"]).unwrap(),
            "sudo apt install pipewire-bin libnotify-bin"
        );
        assert!(install_hint("ID=unknown", &["pw-record"]).is_none());
        assert!(install_hint("ID=fedora", &["$(arbitrary-command)"]).is_none());
    }
}
