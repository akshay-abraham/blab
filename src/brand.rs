// SPDX-License-Identifier: GPL-3.0-only
//! Setup-only SVG rendering. None of this runs in the hotkey listener or worker.
use ratatui_image::picker::ProtocolType;
use ratatui_image::{picker::Picker, protocol::StatefulProtocol};
use std::os::fd::AsRawFd;
pub fn logo() -> Option<StatefulProtocol> {
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../assets/balb.svg"),
        &resvg::usvg::Options::default(),
    )
    .ok()?;
    let mut pixels = resvg::tiny_skia::Pixmap::new(256, 256)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    let rgba = image::RgbaImage::from_raw(256, 256, pixels.take())?;
    // Never query stdin: a timed-out terminal probe can steal subsequent key entry.
    // Metadata and one ioctl are enough; ordinary terminals use the safe halfblock fallback.
    let mut size = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: valid output fd and writable winsize; no terminal modes are modified.
    let known = unsafe { libc::ioctl(std::io::stdout().as_raw_fd(), libc::TIOCGWINSZ, &mut size) }
        == 0
        && size.ws_row > 0
        && size.ws_col > 0
        && size.ws_xpixel >= size.ws_col
        && size.ws_ypixel >= size.ws_row;
    let mut picker = Picker::from_fontsize(if known {
        (size.ws_xpixel / size.ws_col, size.ws_ypixel / size.ws_row)
    } else {
        (8, 16)
    });
    if known && std::env::var_os("TMUX").is_none() {
        let term = std::env::var("TERM").unwrap_or_default();
        if term.contains("foot") {
            picker.set_protocol_type(ProtocolType::Sixel);
        } else if term.contains("kitty") || std::env::var_os("KITTY_WINDOW_ID").is_some() {
            picker.set_protocol_type(ProtocolType::Kitty);
        }
    }
    Some(picker.new_resize_protocol(image::DynamicImage::ImageRgba8(rgba)))
}
#[cfg(test)]
mod tests {
    #[test]
    fn canonical_svg_renders_with_no_external_assets() {
        let tree = resvg::usvg::Tree::from_data(
            include_bytes!("../assets/balb.svg"),
            &resvg::usvg::Options::default(),
        )
        .unwrap();
        let mut pixels = resvg::tiny_skia::Pixmap::new(256, 256).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        assert!(
            pixels
                .pixels()
                .iter()
                .any(|p| p.red() > 150 && p.green() > 60 && p.green() < 170 && p.alpha() > 200)
        );
    }
}
