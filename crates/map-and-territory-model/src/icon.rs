//! A location's icon (epic 39): an SVG, or a PNG with transparency, on disk. It is checked
//! when it is set and turned into one alpha [`Mask`], [`MASK_SIDE`] on its long side, which
//! the map and the key fill with one colour. Its own colours are not kept.
//!
//! The file is untrusted. An SVG is read with nothing outside itself: `<image>` is never
//! followed (on disk or inline), there is no text and no fonts, and entities, patterns,
//! filters and markers are refused, because each can ask for unbounded memory or time.

use std::fs::File;
use std::io::{Cursor, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use resvg::{tiny_skia, usvg};

use super::texture::{image_size, MAX_BYTES, MAX_SIDE};

/// The mask's long side, in pixels.
pub const MASK_SIDE: u32 = 512;
/// The ink a pixel needs to hold back the flood of [`Mask::insides`].
const HALF: u8 = 128;
/// Most elements in an SVG, and most shapes it may draw once its references are expanded.
const MAX_PARTS: usize = 20_000;
/// Most clip paths and masks: a chain of them is followed by recursion.
const MAX_CLIPS: usize = 256;
/// Deepest nesting of an SVG's elements.
const MAX_DEPTH: u32 = 64;

/// An icon's shape: how much ink each pixel takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// `width * height` bytes, row by row from the top.
    pub alpha: Vec<u8>,
}

impl Mask {
    /// The closed insides of the drawing: all of the mask but what a flood from its edge
    /// reaches through pixels under half ink, moving side to side and never corner to corner,
    /// so a thin slanted line still holds. A shape that isn't closed encloses nothing but
    /// its own ink. An unlisted layer fills this with paper under the ink, so no grid line
    /// shows through a bed.
    pub fn insides(&self) -> Mask {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut alpha = vec![u8::MAX; w * h];
        let mut next: Vec<usize> = (0..w)
            .flat_map(|x| [x, (h - 1) * w + x])
            .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
            .collect();
        while let Some(i) = next.pop() {
            if alpha[i] == 0 || self.alpha[i] >= HALF {
                continue;
            }
            alpha[i] = 0;
            let (x, y) = (i % w, i / w);
            if x > 0 {
                next.push(i - 1);
            }
            if x + 1 < w {
                next.push(i + 1);
            }
            if y > 0 {
                next.push(i - w);
            }
            if y + 1 < h {
                next.push(i + w);
            }
        }
        Mask {
            width: self.width,
            height: self.height,
            alpha,
        }
    }

    /// The mask as a PNG, black with the mask as its alpha, for a webview to decode.
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let rgba: Vec<u8> = self.alpha.iter().flat_map(|&a| [0, 0, 0, a]).collect();
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut w| w.write_image_data(&rgba))
            .map_err(|e| format!("can't write the icon's mask: {e}"))?;
        Ok(out)
    }
}

/// The mask of the icon file at `path`, or why it can't be an icon. The one check: what
/// `location.set-icon` refuses and what a later read refuses are the same.
pub fn mask_file(path: &Path) -> Result<Mask, String> {
    let name = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("can't read {name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name} isn't a file"));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("can't read {name}: {e}"))?;
    mask(&bytes).map_err(|e| format!("{name} {e}"))
}

/// The mask of an icon's bytes. An error reads after the file's name.
pub fn mask(bytes: &[u8]) -> Result<Mask, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("is over {} MB", MAX_BYTES >> 20));
    }
    // a decoder that panics on a broken file must not take the app with it
    catch_unwind(AssertUnwindSafe(|| match image_size(bytes) {
        Some(("PNG", w, h)) => png_mask(bytes, w, h),
        Some(_) => Err("isn't an SVG or a PNG".into()),
        None => svg_mask(bytes),
    }))
    .unwrap_or_else(|_| Err("couldn't be drawn".into()))
}

fn too_big(w: impl std::fmt::Display, h: impl std::fmt::Display) -> String {
    format!("is {w} by {h} pixels; the most is {MAX_SIDE} on a side")
}

/// The mask's size for a drawing `w` by `h`: the long side [`MASK_SIDE`], the aspect kept.
fn mask_size(w: f64, h: f64) -> (u32, u32) {
    let scale = f64::from(MASK_SIDE) / w.max(h);
    let side = |v: f64| ((v * scale).round() as u32).clamp(1, MASK_SIDE);
    (side(w), side(h))
}

fn png_mask(bytes: &[u8], w: u32, h: u32) -> Result<Mask, String> {
    // the size is checked from the header, before anything is decoded
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(too_big(w, h));
    }
    let broken = |e: png::DecodingError| format!("isn't a readable PNG: {e}");
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // eight bits a channel, with an alpha channel whatever the file had
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(broken)?;
    let size = reader
        .output_buffer_size()
        .ok_or("isn't a readable PNG: too large")?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).map_err(broken)?;
    let channels = frame.color_type.samples();
    let alpha: Vec<u8> = pixels[..frame.buffer_size()]
        .chunks_exact(channels)
        .map(|p| p[channels - 1])
        .collect();
    if alpha.iter().all(|&a| a == u8::MAX) {
        return Err(
            "has no transparency: an icon's shape is what is opaque on a clear ground".into(),
        );
    }
    if alpha.iter().all(|&a| a == 0) {
        return Err("is transparent all over".into());
    }
    let (width, height) = mask_size(f64::from(frame.width), f64::from(frame.height));
    Ok(Mask {
        width,
        height,
        alpha: resample(&alpha, (frame.width, frame.height), (width, height)),
    })
}

/// For each of `dst` pixels along an axis, the source pixels it takes and their weights,
/// and what the weights add up to. Shrinking averages the area covered; growing
/// interpolates between pixel centres. Whole numbers, so every machine agrees.
fn taps(src: u32, dst: u32) -> (Vec<Vec<(usize, u64)>>, u64) {
    let (src, dst) = (i64::from(src), i64::from(dst));
    if dst < src {
        let rows = (0..dst)
            .map(|i| {
                let (lo, hi) = (i * src, (i + 1) * src);
                (lo / dst..)
                    .take_while(|j| j * dst < hi)
                    .map(|j| (j as usize, (hi.min((j + 1) * dst) - lo.max(j * dst)) as u64))
                    .collect()
            })
            .collect();
        return (rows, src as u64);
    }
    let unit = 2 * dst;
    let rows = (0..dst)
        .map(|i| {
            let at = (2 * i + 1) * src - dst;
            let (j, part) = (at.div_euclid(unit), at.rem_euclid(unit));
            let index = |j: i64| j.clamp(0, src - 1) as usize;
            vec![
                (index(j), (unit - part) as u64),
                (index(j + 1), part as u64),
            ]
        })
        .collect();
    (rows, unit as u64)
}

fn resample(alpha: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let (xs, x_sum) = taps(from.0, to.0);
    let (ys, y_sum) = taps(from.1, to.1);
    // across first: `to.0` sums for each source row
    let across: Vec<u64> = alpha
        .chunks_exact(from.0 as usize)
        .flat_map(|row| {
            xs.iter()
                .map(|t| t.iter().map(|&(j, w)| u64::from(row[j]) * w).sum())
        })
        .collect();
    let sum = x_sum * y_sum;
    let mut out = Vec::with_capacity(to.0 as usize * to.1 as usize);
    for t in &ys {
        for x in 0..to.0 as usize {
            let v: u64 = t
                .iter()
                .map(|&(j, w)| across[j * to.0 as usize + x] * w)
                .sum();
            out.push(((v + sum / 2) / sum) as u8);
        }
    }
    out
}

fn svg_mask(bytes: &[u8]) -> Result<Mask, String> {
    let not = "isn't an SVG or a PNG";
    let text = std::str::from_utf8(bytes).map_err(|_| not)?;
    if text.contains("<!ENTITY") {
        return Err("defines XML entities, which an icon may not".into());
    }
    let xml = usvg::roxmltree::Document::parse_with_options(
        text,
        usvg::roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .map_err(|e| format!("{not}: {e}"))?;
    check_elements(&xml)?;

    let options = usvg::Options {
        max_depth: MAX_DEPTH,
        ..Default::default()
    };
    // nothing an `<image>` names is ever read, on disk or inline
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree =
        usvg::Tree::from_xmltree(&xml, &options, &resolvers).map_err(|e| format!("{not}: {e}"))?;

    // the drawing's own page: its width and height, else its viewBox
    let (w, h) = (tree.size().width(), tree.size().height());
    let most = MAX_SIDE as f32;
    if w > most || h > most {
        return Err(too_big(w, h));
    }
    if w.max(h) < 1.0 {
        return Err(format!("is {w} by {h} pixels, too small to draw"));
    }
    let mut left = MAX_PARTS;
    check_drawing(tree.root(), &mut left)?;

    let (width, height) = mask_size(f64::from(w), f64::from(h));
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or("couldn't be drawn")?;
    let scale = MASK_SIDE as f32 / w.max(h);
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let alpha: Vec<u8> = pixmap.pixels().iter().map(|p| p.alpha()).collect();
    if alpha.iter().all(|&a| a == 0) {
        return Err(
            "draws nothing; text and pictures inside an SVG aren't drawn, so turn text into paths"
                .into(),
        );
    }
    Ok(Mask {
        width,
        height,
        alpha,
    })
}

/// What is refused before the SVG is built, from its elements as written.
fn check_elements(xml: &usvg::roxmltree::Document) -> Result<(), String> {
    let (mut elements, mut clips) = (0, 0);
    for node in xml.descendants().filter(|n| n.is_element()) {
        elements += 1;
        match node.tag_name().name() {
            "clipPath" | "mask" => clips += 1,
            // one shape drawn at every corner of a path: memory without limit
            "marker" => return Err("uses markers; turn them into paths".into()),
            _ => {}
        }
    }
    if elements > MAX_PARTS || clips > MAX_CLIPS {
        return Err("has too many parts for an icon".into());
    }
    Ok(())
}

/// Walks what would be drawn, clip paths and masks each time they are used, and refuses
/// what costs more than an icon should. `left` is how many more shapes may be drawn.
fn check_drawing(group: &usvg::Group, left: &mut usize) -> Result<(), String> {
    if !group.filters().is_empty() {
        return Err("uses a filter effect (a blur, a shadow); take it off".into());
    }
    let mut clip = group.clip_path();
    while let Some(c) = clip {
        check_drawing(c.root(), left)?;
        clip = c.clip_path();
    }
    let mut mask = group.mask();
    while let Some(m) = mask {
        check_drawing(m.root(), left)?;
        mask = m.mask();
    }
    for node in group.children() {
        *left = left
            .checked_sub(1)
            .ok_or("has too many parts for an icon")?;
        match node {
            usvg::Node::Group(g) => check_drawing(g, left)?,
            usvg::Node::Path(p) => {
                let fill = p.fill().map(usvg::Fill::paint);
                let stroke = p.stroke().map(usvg::Stroke::paint);
                if [fill, stroke]
                    .iter()
                    .any(|p| matches!(p, Some(usvg::Paint::Pattern(_))))
                {
                    return Err("uses a pattern fill; turn it into shapes".into());
                }
            }
            _ => {}
        }
    }
    Ok(())
}
