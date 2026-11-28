//! The Hex Noise layer's hexes (epic 35 story 11a): which hexes the noise covers on a map and
//! each one's value, worked out here so the adapter draws them and a hatch layer (story 11b)
//! reads them from the projection (`derived.rs`) instead of re-deriving the noise.
//!
//! The field is seeded Perlin noise, ported exactly from the 2025 TypeScript (`src/lib/noise.ts`
//! and `random.ts`): the same seed text gives the same permutation. A hex is sampled at its
//! offset column and row (the tiling's own coordinates, `hexTiles`), its value is bent by gamma
//! and it is kept when it lies between the layer's minimum and maximum. The hexes come back as
//! true axial coordinates, the ones a freeform layer's cells and a hatch's exclusions use.
//!
//! What is not in the key: the layer's intensity (the grey of shape mode), mode and terrain.
//! They draw, they don't change which hexes are covered, so the cells stay put when they change
//! and `HexNoise::settle` fills what they decide (the terrain, or the tone and grey) each time.

use rhizome_core::{Node, Tree, Value};
use serde::Serialize;

use super::hatch;
use super::kinds::BASE_TYPES;
use super::palette::TerrainState;
use super::print;

/// The tiling reaches this many hexes past the paper's edge (`hexTiles` default).
const PADDING: i32 = 2;

/// Everything the covered hexes depend on. Two equal inputs give the same cells, so a layer
/// whose inputs held keeps the cells it had.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Inputs {
    pub seed: String,
    pub frequency: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub gamma: f64,
    pub min: f64,
    pub max: f64,
    /// The paper in paper px.
    pub paper: (f64, f64),
    pub grid_size: f64,
    pub flat: bool,
}

/// The hexes one Hex Noise layer covers, parallel arrays so the mirror stays small: hex `i` is
/// axial `(q[i], r[i])` with value `v[i]` in 0..=1, after gamma.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HexNoise {
    /// Changes whenever the inputs do: what the webview keys the layer's drawing on.
    pub key: String,
    pub q: Vec<i32>,
    pub r: Vec<i32>,
    pub v: Vec<f32>,
    /// The style key a hatch layer hatches these hexes under. Paint mode: the terrain the layer
    /// paints, resolved (`terrain_of`), the layer's setting terrain id or the setting's first
    /// when it names none. Shape mode: `hatch::SHADING`. Not part of `key`: it comes from
    /// the setting, not the noise, and `derive` leaves it empty for the projection to fill.
    pub terrain: String,
    /// Shape mode only (empty in paint mode): each hex's tone for a hatch layer, `1 - v *
    /// intensity`, so a darker hex has more tone and hatches denser. Worked out in `settle`
    /// from the layer's intensity and not part of `key`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tone: Vec<f32>,
    /// Shape mode only: each hex's grey level, `floor(v * 255 * intensity)`. The noise draws it
    /// and a hatch layer inks with it, so there is one formula.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grey: Vec<u8>,
    /// What `tone` and `grey` were worked out from: empty in paint mode, else the intensity.
    /// The webview keeps what it built from them while this and `key` hold.
    pub shade_key: String,
    #[serde(skip)]
    pub(crate) inputs: Inputs,
}

impl HexNoise {
    pub(crate) fn inputs(&self) -> &Inputs {
        &self.inputs
    }

    pub fn len(&self) -> usize {
        self.v.len()
    }

    /// Fills what the layer's own values decide, which the cells' `key` leaves out: the terrain
    /// a paint-mode layer paints, or in shape mode the tone and grey of each hex and the style
    /// key (`hatch::SHADING`) a hatch layer inks them with.
    pub(crate) fn settle(&mut self, tree: &Tree, layer: &Node<'_>, map: &Node<'_>) {
        self.tone.clear();
        self.grey.clear();
        if is_paint(layer) {
            self.terrain = terrain_of(tree, layer, map);
            self.shade_key.clear();
            return;
        }
        let intensity = match layer.value("intensity") {
            Some(Value::Float(f)) => f,
            Some(Value::Int(i)) => i as f64,
            _ => 1.0,
        }
        .clamp(0.0, 1.0);
        for &v in &self.v {
            let dark = f64::from(v) * intensity;
            self.tone.push((1.0 - dark) as f32);
            self.grey.push((dark * 255.0).floor() as u8);
        }
        self.terrain = hatch::SHADING.to_string();
        self.shade_key = intensity.to_string();
    }

    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }
}

/// Whether a Hex Noise layer is in paint mode (terrain colour) and not shape mode (grey).
pub fn is_paint(layer: &Node<'_>) -> bool {
    matches!(layer.value("mode"), Some(Value::Choice(c)) if c == "paint")
}

/// The setting a map draws with, by the cascade: the map's own `palette` reference, else the
/// campaign's.
fn palette_of<'a>(tree: &'a Tree, map: &Node<'a>) -> Option<Node<'a>> {
    map.resolve(super::palette::REF)
        .or_else(|| tree.at(super::CAMPAIGN)?.resolve(super::palette::REF))
}

/// The terrain id a Hex Noise layer paints: its `terrain` when the map's setting has it, else
/// the setting's first. With no setting at all (the code fallback) the terrains are the five base
/// types. The one place this is resolved: the projection carries it (`HexNoise::terrain`) and
/// `hatch.disconnect` calls it.
pub fn terrain_of(tree: &Tree, layer: &Node<'_>, map: &Node<'_>) -> String {
    let want = match layer.value("terrain") {
        Some(Value::Text(t)) => t,
        _ => String::new(),
    };
    let Some(palette) = palette_of(tree, map) else {
        return if BASE_TYPES.contains(&want.as_str()) {
            want
        } else {
            BASE_TYPES[0].to_string()
        };
    };
    let terrains: Vec<TerrainState> = match palette.value("terrains") {
        Some(Value::Shaped(j)) => serde_json::from_value(j).unwrap_or_default(),
        _ => Vec::new(),
    };
    terrains
        .iter()
        .find(|t| t.id == want)
        .or(terrains.first())
        .map(|t| t.id.clone())
        .unwrap_or_default()
}

/// A hex noise layer's inputs on its map: its own values, the map's paper and its grid.
pub fn inputs_of(layer: &Node<'_>, map: &Node<'_>) -> Inputs {
    let float = |n: &Node<'_>, key: &str, default: f64| match n.value(key) {
        Some(Value::Float(f)) => f,
        Some(Value::Int(i)) => i as f64,
        _ => default,
    };
    let grid = map
        .order("layers")
        .into_iter()
        .find(|n| n.type_name() == "hexgrid");
    let size = print::paper_size(print::paper_of(map).as_ref());
    let paper = (size.w, size.h);
    Inputs {
        seed: match layer.value("seed") {
            Some(Value::Text(t)) => t,
            _ => "seed".into(),
        },
        frequency: float(layer, "frequency", 0.15).max(0.0),
        offset_x: float(layer, "offsetX", 0.0),
        offset_y: float(layer, "offsetY", 0.0),
        gamma: float(layer, "gamma", 1.0).max(0.0001),
        min: float(layer, "min", 0.0).clamp(0.0, 1.0),
        max: float(layer, "max", 1.0).clamp(0.0, 1.0),
        paper,
        grid_size: grid
            .as_ref()
            .map_or(16.0, |g| float(g, "size", 16.0))
            .max(4.0),
        flat: grid.as_ref().is_some_and(
            |g| matches!(g.value("orientation"), Some(Value::Choice(c)) if c == "flat"),
        ),
    }
}

/// The hexes `inputs` cover, in the order the tiling visits them.
pub fn derive(inputs: Inputs) -> HexNoise {
    let perlin = Perlin::new(&inputs.seed);
    let mut out = HexNoise {
        key: format!("{inputs:?}"),
        ..HexNoise::default()
    };
    let sqrt3 = 3f64.sqrt();
    let radius = inputs.grid_size;
    let (w, h) = inputs.paper;
    let mut visit = |col: i32, row: i32| {
        let mut v = perlin.normalized_2d(
            f64::from(col) * inputs.frequency + inputs.offset_x,
            f64::from(row) * inputs.frequency + inputs.offset_y,
        );
        v = v.powf(inputs.gamma);
        if v < inputs.min || v > inputs.max {
            return;
        }
        let (q, r) = if inputs.flat {
            (col, row - ((col - (col & 1)) >> 1))
        } else {
            (col - ((row - (row & 1)) >> 1), row)
        };
        out.q.push(q);
        out.r.push(r);
        out.v.push(v as f32);
    };
    if inputs.flat {
        let (col_step, row_step) = (1.5 * radius, sqrt3 * radius);
        let cols = (w / col_step).ceil() as i32 + PADDING;
        let rows = (h / row_step).ceil() as i32 + PADDING;
        let (cmax, rmax) = (
            (f64::from(cols) / 2.0).ceil() as i32,
            (f64::from(rows) / 2.0).ceil() as i32,
        );
        for c in -cmax..=cmax {
            for rr in -rmax..=rmax {
                visit(c, rr);
            }
        }
    } else {
        let (col_step, row_step) = (sqrt3 * radius, 1.5 * radius);
        let cols = (w / col_step).ceil() as i32 + PADDING;
        let rows = (h / row_step).ceil() as i32 + PADDING;
        let (cmax, rmax) = (
            (f64::from(cols) / 2.0).ceil() as i32,
            (f64::from(rows) / 2.0).ceil() as i32,
        );
        for rr in -rmax..=rmax {
            for c in -cmax..=cmax {
                visit(c, rr);
            }
        }
    }
    out.inputs = inputs;
    out
}

/// Seeded 2D Perlin noise; the same seed text always builds the same permutation.
pub struct Perlin {
    perm: [u8; 512],
}

const GRAD2: [(f64, f64); 8] = [
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (
        std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ),
    (
        -std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ),
    (
        std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ),
    (
        -std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ),
];

impl Perlin {
    pub fn new(seed: &str) -> Self {
        let mut rng = Sfc32::seeded(seed);
        let mut p: Vec<u8> = (0..=255).collect();
        for i in (1..=255usize).rev() {
            let j = (rng.float() * (i + 1) as f64).floor() as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        perm[..256].copy_from_slice(&p);
        perm[256..].copy_from_slice(&p);
        Self { perm }
    }

    /// The permutation table's first 256 entries.
    #[cfg(test)]
    pub fn table(&self) -> &[u8] {
        &self.perm[..256]
    }

    /// In -1..=1.
    pub fn noise_2d(&self, x: f64, y: f64) -> f64 {
        let (fx, fy) = (x.floor(), y.floor());
        let xi = (fx as i64 & 255) as usize;
        let yi = (fy as i64 & 255) as usize;
        let (xf, yf) = (x - fx, y - fy);
        let (u, v) = (fade(xf), fade(yf));
        let p = |i: usize| usize::from(self.perm[i]);
        let aa = p(xi) + yi;
        let ab = p(xi) + yi + 1;
        let ba = p(xi + 1) + yi;
        let bb = p(xi + 1) + yi + 1;
        let g = |i: usize| GRAD2[p(i) & 7];
        let dot = |g: (f64, f64), x: f64, y: f64| g.0 * x + g.1 * y;
        let n_aa = dot(g(aa), xf, yf);
        let n_ba = dot(g(ba), xf - 1.0, yf);
        let n_ab = dot(g(ab), xf, yf - 1.0);
        let n_bb = dot(g(bb), xf - 1.0, yf - 1.0);
        lerp(lerp(n_aa, n_ba, u), lerp(n_ab, n_bb, u), v)
    }

    /// In 0..=1.
    pub fn normalized_2d(&self, x: f64, y: f64) -> f64 {
        // `fit(n, -1, 1, 0, 1)`: lerp(0, 1, clamp((n + 1) / 2))
        let t = ((self.noise_2d(x, y) - -1.0) / (1.0 - -1.0)).clamp(0.0, 1.0);
        lerp(0.0, 1.0, t)
    }
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + t * (b - a)
}

/// The 2025 `createRNG`: xfnv1a over the seed's UTF-16 units, splitmix32 to four words, sfc32.
struct Sfc32 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
}

impl Sfc32 {
    fn seeded(seed: &str) -> Self {
        let mut h: u32 = 2_166_136_261;
        for unit in seed.encode_utf16() {
            h ^= u32::from(unit);
            h = h.wrapping_mul(16_777_619);
        }
        h = h.wrapping_add(h << 13);
        h ^= h >> 7;
        h = h.wrapping_add(h << 3);
        h ^= h >> 17;
        h = h.wrapping_add(h << 5);
        let mut s = h;
        let mut split = || {
            s = s.wrapping_add(0x9e37_79b9);
            let mut t = (s ^ (s >> 16)).wrapping_mul(0x85eb_ca6b);
            t = (t ^ (t >> 13)).wrapping_mul(0xc2b2_ae35);
            t ^ (t >> 16)
        };
        Self {
            a: split(),
            b: split(),
            c: split(),
            d: split(),
        }
    }

    fn float(&mut self) -> f64 {
        let t = self.a.wrapping_add(self.b);
        self.a = self.b ^ (self.b >> 9);
        self.b = self.c.wrapping_add(self.c << 3);
        self.c = self.c.rotate_left(21);
        self.d = self.d.wrapping_add(1);
        let r = t.wrapping_add(self.d);
        self.c = self.c.wrapping_add(r);
        f64::from(r) / 4_294_967_296.0
    }
}
