//! The Caxi icon in every size the app needs.
//!
//! The artwork lives in `assets/` (see `tools/generate_icons.py`): `caxi.ico`
//! is embedded in the executable by `build.rs`, and the raw RGBA blobs below
//! feed the window icon, the settings UI and the tray icon, so no image
//! decoder is needed at run time.

const RGBA_32: &[u8] = include_bytes!("../../../assets/caxi-32.rgba");
const RGBA_64: &[u8] = include_bytes!("../../../assets/caxi-64.rgba");
const RGBA_256: &[u8] = include_bytes!("../../../assets/caxi-256.rgba");

/// Accent colour taken from the logo (leaf green).
pub const GREEN: [u8; 3] = [0x3F, 0x8A, 0x3A];

/// RGBA (straight alpha) square icon; `size` is 32, 64 or 256.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    match size {
        32 => RGBA_32,
        64 => RGBA_64,
        _ => RGBA_256,
    }
    .to_vec()
}

/// Tray icon: the logo when Caxi is on, a faded grey version when it is off.
pub fn tray_rgba(active: bool) -> Vec<u8> {
    let mut px = icon_rgba(32);
    if !active {
        grayscale_dim(&mut px);
    }
    px
}

/// Desaturates and fades an RGBA buffer in place.
pub fn grayscale_dim(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0 {
        let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
        p[0] = l;
        p[1] = l;
        p[2] = l;
        p[3] = (p[3] as f32 * 0.55) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blobs_have_the_expected_size() {
        assert_eq!(icon_rgba(32).len(), 32 * 32 * 4);
        assert_eq!(icon_rgba(64).len(), 64 * 64 * 4);
        assert_eq!(icon_rgba(256).len(), 256 * 256 * 4);
    }

    #[test]
    fn icon_keeps_transparency_and_artwork() {
        let px = icon_rgba(256);
        assert_eq!(px[3], 0, "corner is transparent");
        let centre = (128 * 256 + 128) * 4;
        assert_eq!(px[centre + 3], 255, "centre is opaque");
        let opaque = px.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
        assert!(
            opaque > 256 * 256 / 4,
            "artwork fills a good part of the icon"
        );
    }

    #[test]
    fn disabled_tray_icon_is_grey_and_fainter() {
        let on = tray_rgba(true);
        let off = tray_rgba(false);
        assert_eq!(on.len(), off.len());
        assert_ne!(on, off);
        for p in off.as_chunks::<4>().0 {
            assert!(p[0] == p[1] && p[1] == p[2]);
        }
        let max_alpha = off.as_chunks::<4>().0.iter().map(|p| p[3]).max().unwrap();
        assert!(max_alpha < 200);
    }
}
