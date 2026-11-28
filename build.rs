// SPDX-License-Identifier: GPL-3.0-only
use std::{env, path};
fn main() {
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-changed=build.rs");
    let directories: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    let missing: Vec<_> = ["pw-record", "wl-copy", "notify-send", "wpctl"]
        .into_iter()
        .filter(|tool| {
            !directories
                .iter()
                .any(|p| path::Path::new(p).join(tool).is_file())
        })
        .collect();
    if !missing.is_empty() {
        println!(
            "cargo:warning=Balb runtime tools missing on this build host: {}. Run balb doctor after installation.",
            missing.join(", ")
        );
        println!(
            "cargo:warning=Fedora KDE packages: pipewire-utils wl-clipboard libnotify wireplumber xdg-desktop-portal-kde"
        );
    }
}
