//! __NAME__: __DESCRIPTION__
//!
//! EffectCraft WebAssembly effect plug-in (WebAssembly ABI 1).
//! Build: `cargo build --release --target wasm32-unknown-unknown`

use std::cell::RefCell;

const MANIFEST: &str = r#"{
  "api": 1,
  "id": "__ID__",
  "name": "__NAME__",
  "category": "__CATEGORY__",
  "version": "0.1.0",
  "author": "__AUTHOR__",
  "description": "__DESCRIPTION__",
  "params": [
    {"id": "mix", "name": "Mix", "type": "slider", "default": 50, "min": 0, "max": 100, "decimals": 1},
    {"id": "tint", "name": "Tint", "type": "color", "default": [1.0, 0.72, 0.35, 1.0]}
  ]
}"#;

const EXPECTED_NPARAMS: usize = 5; // mix (1) + tint rgba (4)

thread_local! {
    static BUF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Pure pixel kernel, testable on the host with `cargo test`.
/// `pixels` holds premultiplied RGBA f32 values in row-major order.
pub fn render_pixels(
    pixels: &mut [[f32; 4]],
    _width: usize,
    _height: usize,
    mix: f32,
    tint: [f32; 3],
    _time: f64,
    _scale: f64,
) {
    let m = mix.clamp(0.0, 1.0);
    if m <= 0.0 {
        return;
    }
    for c in pixels.iter_mut() {
        let a = c[3];
        if a <= 0.0 {
            continue;
        }
        // Un-premultiply, apply color math preserving >1.0 HDR values, then re-premultiply.
        let r = c[0] / a;
        let g = c[1] / a;
        let b = c[2] / a;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        c[0] = (r * (1.0 - m) + lum * tint[0] * m).max(0.0) * a;
        c[1] = (g * (1.0 - m) + lum * tint[1] * m).max(0.0) * a;
        c[2] = (b * (1.0 - m) + lum * tint[2] * m).max(0.0) * a;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ec_api_version() -> i32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn ec_manifest_ptr() -> i32 {
    MANIFEST.as_ptr() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn ec_manifest_len() -> i32 {
    MANIFEST.len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn ec_alloc(bytes: i32) -> i32 {
    BUF.with(|b| {
        let mut b = b.borrow_mut();
        let words = (bytes.max(0) as usize).div_ceil(8);
        if b.len() < words {
            b.resize(words, 0);
        }
        b.as_mut_ptr() as i32
    })
}

/// # Safety
/// The host passes valid pointers into linear memory allocated by `ec_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ec_render(
    pixels: i32,
    width: i32,
    height: i32,
    params: i32,
    nparams: i32,
    time: f64,
    scale: f64,
) -> i32 {
    if nparams < EXPECTED_NPARAMS as i32 || width < 0 || height < 0 {
        return 1;
    }
    let count = match (width as usize).checked_mul(height as usize) {
        Some(n) => n,
        None => return 1,
    };
    let p = unsafe { std::slice::from_raw_parts(params as *const f64, nparams as usize) };
    let px = unsafe { std::slice::from_raw_parts_mut(pixels as *mut [f32; 4], count) };
    let mix = (p[0] / 100.0) as f32;
    let tint = [p[1] as f32, p[2] as f32, p[3] as f32];
    render_pixels(px, width as usize, height as usize, mix, tint, time, scale);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tints_opaque_pixel_and_preserves_transparent() {
        let mut px = [[0.2, 0.6, 0.8, 1.0], [0.0, 0.0, 0.0, 0.0]];
        render_pixels(&mut px, 2, 1, 0.5, [1.0, 0.5, 0.0], 0.0, 1.0);
        assert!(px[0][0] > 0.2, "red channel should shift toward warm tint");
        assert!(px[0][2] < 0.8, "blue channel should decrease toward warm tint");
        assert_eq!(px[1], [0.0, 0.0, 0.0, 0.0], "transparent pixel stays untouched");
    }

    #[test]
    fn zero_mix_is_identity() {
        let orig = [[0.4, 0.2, 0.1, 0.5]];
        let mut px = orig;
        render_pixels(&mut px, 1, 1, 0.0, [1.0, 0.0, 0.0], 0.0, 1.0);
        assert_eq!(px, orig);
    }
}
