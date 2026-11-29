// SPDX-License-Identifier: GPL-3.0-only
use std::{env, path::Path};
fn main() {
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-changed=build.rs");
    let paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    let has = |tool: &str| {
        paths
            .iter()
            .any(|path| Path::new(path).join(tool).is_file())
    };
    if !["pw-record", "parec", "arecord"]
        .iter()
        .any(|tool| has(tool))
        || !["wl-copy", "xclip", "xsel"].iter().any(|tool| has(tool))
        || !has("notify-send")
    {
        println!(
            "cargo:warning=Some runtime helpers are absent on this build host. Run blab setup after installation to select your desktop adapters and see suggested dependency commands."
        );
    }
}
