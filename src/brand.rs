// SPDX-License-Identifier: GPL-3.0-only
//! Setup-only SVG rendering. None of this runs in the hotkey listener or worker.
use ratatui_image::{picker::Picker, protocol::StatefulProtocol};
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
    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::from_fontsize((8, 16)));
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
