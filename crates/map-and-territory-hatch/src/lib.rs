//! The hatch kernel for the render worker: `preset-modifiers` over a shared buffer, as plain
//! exported functions with no wasm-bindgen (the shape of `packages/modifiers/wasm-check`, whose
//! `scripts/verify-wasm.mjs` holds it to the native bytes). Story 3b of epic 35.
//!
//! The worker allocates with `alloc`, writes the tone field and the params into memory, calls
//! `hatch`, reads the coverage back and `free`s. It re-reads `memory.buffer` after every call:
//! a call can grow it. The exports are unmangled only on wasm32, so a native test binary (and
//! libc's own `free`) never sees them; native tests call them as ordinary functions.

use preset_modifiers::hatch::{self as h, Coverage, Frame, Hatch, Pattern, Precision};

/// Params, as f64: pattern (0 lines, 1 dashes, 2 crosses, 3 stipple), layers, spacing (paper px),
/// angle, weight, pen, cross_size, cross_aspect, jitter, seed, then the frame: origin x, origin
/// y (paper px), scale (raster px per paper px).
pub const PARAMS: usize = 13;

/// A zeroed, 8-byte aligned buffer of at least `bytes` bytes. Give it back with `free`.
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    let v = vec![0u64; bytes.div_ceil(8).max(1)];
    Box::leak(v.into_boxed_slice()).as_mut_ptr() as *mut u8
}

/// Frees what `alloc(bytes)` returned.
///
/// # Safety
/// `ptr` must come from `alloc(bytes)` with this same `bytes`, and not be used afterwards.
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut u8, bytes: usize) {
    let words = bytes.div_ceil(8).max(1);
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
        ptr as *mut u64,
        words,
    )));
}

fn parse(p: &[f64]) -> (Hatch, Frame) {
    let pattern = match p[0] as i64 {
        0 => Pattern::Lines,
        1 => Pattern::Dashes,
        2 => Pattern::Crosses,
        _ => Pattern::Stipple,
    };
    (
        Hatch {
            pattern,
            layers: p[1] as u8,
            spacing: p[2],
            angle: p[3],
            weight: p[4],
            pen: p[5],
            cross_size: p[6],
            cross_aspect: p[7],
            jitter: p[8],
            seed: p[9] as i64,
        },
        Frame {
            origin: (p[10], p[11]),
            scale: p[12],
        },
    )
}

/// Hatches the `w` x `height` tone at `t_ptr` into `out_ptr` (w*height*4 bytes, or *8 when this
/// returns 1: crosses with two or more layers are f64) and, unless `marks_ptr` is 0, the mark ids
/// into `marks_ptr` (w*height*4 bytes).
///
/// # Safety
/// Every pointer must come from `alloc` with room for what is described above.
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub unsafe extern "C" fn hatch(
    t_ptr: *const f32,
    w: usize,
    height: usize,
    params_ptr: *const f64,
    out_ptr: *mut u8,
    marks_ptr: *mut u32,
) -> u32 {
    let t = std::slice::from_raw_parts(t_ptr, w * height);
    let (hatch, frame) = parse(std::slice::from_raw_parts(params_ptr, PARAMS));
    let spec = hatch.resolve_at(frame.scale);
    let marks = if marks_ptr.is_null() {
        None
    } else {
        Some(std::slice::from_raw_parts_mut(marks_ptr, w * height))
    };
    match h::coverage_precision(&spec) {
        Precision::F32 => {
            let out = std::slice::from_raw_parts_mut(out_ptr as *mut f32, w * height);
            h::hatch(t, w, height, &spec, &frame, Coverage::F32(out), marks);
            0
        }
        Precision::F64 => {
            let out = std::slice::from_raw_parts_mut(out_ptr as *mut f64, w * height);
            h::hatch(t, w, height, &spec, &frame, Coverage::F64(out), marks);
            1
        }
    }
}

/// How many raster pixels of tone a crop needs beyond the pixels it wants exact
/// (`Spec::tone_margin`), for the params' pattern at `scale`.
///
/// # Safety
/// `params_ptr` must come from `alloc`, holding `PARAMS` f64s.
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub unsafe extern "C" fn tone_margin(params_ptr: *const f64, scale: f64) -> usize {
    let (hatch, _) = parse(std::slice::from_raw_parts(params_ptr, PARAMS));
    hatch.resolve_at(scale).tone_margin(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pattern: f64, spacing: f64, frame: [f64; 3]) -> Vec<f64> {
        let mut p = vec![pattern, 1.0, spacing, 30.0, 1.0, 1.0, 1.0, 1.0, 0.0, 7.0];
        p.extend(frame);
        p
    }

    /// Runs the exported function on host memory, the way the worker does on wasm memory.
    fn run(tone: &[f32], w: usize, h: usize, p: &[f64]) -> (Vec<f32>, u32) {
        unsafe {
            let tp = alloc(tone.len() * 4) as *mut f32;
            std::slice::from_raw_parts_mut(tp, tone.len()).copy_from_slice(tone);
            let pp = alloc(PARAMS * 8) as *mut f64;
            std::slice::from_raw_parts_mut(pp, PARAMS).copy_from_slice(p);
            let op = alloc(w * h * 8);
            let precision = hatch(tp, w, h, pp, op, std::ptr::null_mut());
            let out = if precision == 0 {
                std::slice::from_raw_parts(op as *const f32, w * h).to_vec()
            } else {
                std::slice::from_raw_parts(op as *const f64, w * h)
                    .iter()
                    .map(|&v| v as f32)
                    .collect()
            };
            free(tp as *mut u8, tone.len() * 4);
            free(pp as *mut u8, PARAMS * 8);
            free(op, w * h * 8);
            (out, precision)
        }
    }

    #[test]
    fn full_tone_lines_ink_something_and_zero_tone_inks_nothing() {
        let (w, h) = (60, 40);
        let p = params(0.0, 6.0, [0.0, 0.0, 1.0]);
        let (full, _) = run(&vec![1.0; w * h], w, h, &p);
        assert!(full.iter().any(|&c| c > 0.5));
        let (none, _) = run(&vec![0.0; w * h], w, h, &p);
        assert!(none.iter().all(|&c| c == 0.0));
    }

    #[test]
    fn a_crop_with_a_shifted_frame_equals_the_full_render() {
        let (w, h) = (120, 90);
        let tone: Vec<f32> = (0..w * h)
            .map(|i| 0.5 + 0.4 * ((i % w) as f32 * 0.13).sin() * ((i / w) as f32 * 0.11).cos())
            .collect();
        let (cx, cy, cw, ch) = (30usize, 20usize, 50usize, 40usize);
        for (pattern, scale) in [(0.0, 1.0), (1.0, 2.0), (2.0, 1.5), (3.0, 2.0)] {
            let p = params(pattern, 5.0, [0.0, 0.0, scale]);
            let (full, _) = run(&tone, w, h, &p);
            let margin = unsafe { tone_margin(p.as_ptr(), scale) };
            let (x0, y0) = (cx - margin.min(cx), cy - margin.min(cy));
            let (x1, y1) = ((cx + cw + margin).min(w), (cy + ch + margin).min(h));
            let (pw, ph) = (x1 - x0, y1 - y0);
            let mut crop = Vec::with_capacity(pw * ph);
            for y in y0..y1 {
                crop.extend_from_slice(&tone[y * w + x0..y * w + x1]);
            }
            let frame = Frame::IDENTITY.shifted(0, 0);
            let mut q = p.clone();
            q[10] = frame.origin.0 + x0 as f64 / scale;
            q[11] = frame.origin.1 + y0 as f64 / scale;
            let (part, _) = run(&crop, pw, ph, &q);
            for y in cy..cy + ch {
                for x in cx..cx + cw {
                    assert_eq!(
                        full[y * w + x],
                        part[(y - y0) * pw + (x - x0)],
                        "pattern {pattern} scale {scale} at ({x},{y})"
                    );
                }
            }
        }
    }

    #[test]
    fn the_marks_buffer_equals_the_crates_own_and_is_optional() {
        let (w, h) = (70, 50);
        let tone = vec![0.6f32; w * h];
        for pattern in [0.0, 1.0, 2.0, 3.0] {
            let p = params(pattern, 6.0, [0.0, 0.0, 1.5]);
            let (spec, frame) = {
                let (hh, f) = parse(&p);
                (hh.resolve_at(f.scale), f)
            };
            let mut want_cov = vec![0f32; w * h];
            let mut want = vec![0u32; w * h];
            h::hatch(
                &tone,
                w,
                h,
                &spec,
                &frame,
                Coverage::F32(&mut want_cov),
                Some(&mut want),
            );
            unsafe {
                let tp = alloc(tone.len() * 4) as *mut f32;
                std::slice::from_raw_parts_mut(tp, tone.len()).copy_from_slice(&tone);
                let pp = alloc(PARAMS * 8) as *mut f64;
                std::slice::from_raw_parts_mut(pp, PARAMS).copy_from_slice(&p);
                let op = alloc(w * h * 8);
                let mp = alloc(w * h * 4) as *mut u32;
                hatch(tp, w, h, pp, op, mp);
                let got = std::slice::from_raw_parts(mp, w * h);
                assert_eq!(got, &want[..], "pattern {pattern}");
                assert!(want.iter().any(|&m| m != 0), "pattern {pattern} inks");
                free(tp as *mut u8, tone.len() * 4);
                free(pp as *mut u8, PARAMS * 8);
                free(op, w * h * 8);
                free(mp as *mut u8, w * h * 4);
            }
        }
    }

    #[test]
    fn crosses_with_two_layers_come_back_as_f64() {
        let mut p = params(2.0, 8.0, [0.0, 0.0, 1.0]);
        p[1] = 2.0;
        let (_, precision) = run(&vec![0.6; 40 * 40], 40, 40, &p);
        assert_eq!(precision, 1);
    }
}
