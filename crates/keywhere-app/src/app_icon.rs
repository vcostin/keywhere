//! The amber key as the window's task-bar icon, rendered from the logo SVG.
//!
//! GPUI 0.3 takes one image per window (`WindowOptions::icon`) and uses it
//! on X11 (`_NET_WM_ICON`) only. Wayland compositors take the icon from the
//! `.desktop` file that matches the app id.

use std::sync::Arc;

const LOGO: &[u8] = include_bytes!("../../../assets/keywhere-key.svg");
/// Large enough for HiDPI task bars; window managers scale it down.
const SIZE: u32 = 128;

/// The icon for `WindowOptions::icon`, or `None` if the SVG doesn't render.
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    render(SIZE).map(Arc::new)
}

fn render(size: u32) -> Option<image::RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(LOGO, &usvg::Options::default()).ok()?;
    let view = tree.size();
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / view.width().max(view.height());
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied RGBA; GPUI wants straight RGBA.
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(size, size, rgba)
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_with_visible_pixels() {
        let img = super::window_icon().expect("icon renders");
        assert_eq!((img.width(), img.height()), (super::SIZE, super::SIZE));
        assert!(img.pixels().any(|p| p.0[3] == 255), "icon is empty");
    }
}
