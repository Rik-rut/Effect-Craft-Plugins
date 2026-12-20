//! __NAME__: __DESCRIPTION__
//!
//! EffectCraft WebAssembly effect plug-in (WebAssembly ABI 2 — neighbouring frames).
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
    {"id": "blend", "name": "Temporal Blend", "type": "slider", "default": 50, "min": 0, "max": 100, "decimals": 1},
    {"id": "bias", "name": "Previous Weight", "type": "slider", "default": 50, "min": 0, "max": 100, "decimals": 1}
  ]
}"#;

const EXPECTED_NPARAMS: usize = 2;

thread_local! {
    static BUF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// Pure temporal pixel kernel, testable on the host with `cargo test`.
/// `flags`: bit 0 = `prev` holds a real frame, bit 1 = `next` holds a real frame.
pub fn render_pixels_temporal(
    pixels: &mut [[f32; 4]],
    prev: &[[f32; 4]],
    next: &[[f32; 4]],
    flags: i32,
    blend: f32,
    prev_weight: f32,
    time: f64,
) {
    let m = blend.clamp(0.0, 1.0);
    if m <= 0.0 {
        return;
    }
    let has_prev = (flags & 1) != 0 && prev.len() == pixels.len();
    let has_next = (flags & 2) != 0 && next.len() == pixels.len();
    let pw = prev_weight.clamp(0.0, 1.0);

    if has_prev || has_next {
        for i in 0..pixels.len() {
            let cur = pixels[i];
            let neighbour = match (has_prev, has_next) {
                (true, true) => [
                    prev[i][0] * pw + next[i][0] * (1.0 - pw),
                    prev[i][1] * pw + next[i][1] * (1.0 - pw),
                    prev[i][2] * pw + next[i][2] * (1.0 - pw),
                    prev[i][3] * pw + next[i][3] * (1.0 - pw),
                ],
                (true, false) => prev[i],
                (false, true) => next[i],
                (false, false) => cur,
            };
            pixels[i] = [
                cur[0] * (1.0 - m) + neighbour[0] * m,
                cur[1] * (1.0 - m) + neighbour[1] * m,
                cur[2] * (1.0 - m) + neighbour[2] * m,
                cur[3] * (1.0 - m) + neighbour[3] * m,
            ];
        }
    } else {
        // Fallback when rendered without neighbours (e.g. Plug-in Library single-frame preview):
        // gently modulate contrast over time so the preview demonstrates animation.
        let pulse = 0.85 + 0.15 * (time * core::f64::consts::TAU * 0.5).sin() as f32;
        let factor = 1.0 - m * (1.0 - pulse);
        for c in pixels.iter_mut() {
            if c[3] <= 0.0 {
                continue;
            }
            c[0] = (c[0] * factor).max(0.0);
            c[1] = (c[1] * factor).max(0.0);
            c[2] = (c[2] * factor).max(0.0);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ec_api_version() -> i32 {
    2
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
pub unsafe extern "C" fn ec_render2(
    pixels: i32,
    width: i32,
    height: i32,
    params: i32,
    nparams: i32,
    time: f64,
    _scale: f64,
    prev: i32,
    _prev_time: f64,
    next: i32,
    _next_time: f64,
    flags: i32,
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
    let prev_px = unsafe { std::slice::from_raw_parts(prev as *const [f32; 4], count) };
    let next_px = unsafe { std::slice::from_raw_parts(next as *const [f32; 4], count) };
    let blend = (p[0] / 100.0) as f32;
    let prev_weight = (p[1] / 100.0) as f32;
    render_pixels_temporal(px, prev_px, next_px, flags, blend, prev_weight, time);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blends_neighbour_frames_when_present() {
        let mut cur = [[1.0, 0.0, 0.0, 1.0]];
        let prev = [[0.0, 1.0, 0.0, 1.0]];
        let next = [[0.0, 0.0, 1.0, 1.0]];
        render_pixels_temporal(&mut cur, &prev, &next, 3, 0.5, 0.5, 1.0);
        assert!((cur[0][0] - 0.5).abs() < 1e-6);
        assert!((cur[0][1] - 0.25).abs() < 1e-6);
        assert!((cur[0][2] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn fallback_without_neighbours_preserves_transparent() {
        let mut cur = [[0.8, 0.8, 0.8, 1.0], [0.0, 0.0, 0.0, 0.0]];
        let empty = [[0.0; 4]; 2];
        render_pixels_temporal(&mut cur, &empty, &empty, 0, 0.5, 0.5, 0.0);
        assert!(cur[0][0] < 0.8, "opaque pixel should reflect preview modulation at t=0");
        assert_eq!(cur[1], [0.0, 0.0, 0.0, 0.0]);
    }
}
