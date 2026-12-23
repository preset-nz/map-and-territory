//! The kinds, their policy and their values. Layer values use the 2025 adapter state
//! field names, so a row's values are the adapter's `state` with colours converted.

use rhizome_core::{NodeType, Origin, Shape, ValueSpec};
use rhizome_pom::Kinds;

/// Where the pinned anchors sit: the map's z-order, index 0 at the bottom.
pub const LAYERS: &str = "layers";
/// The map's furniture (title, compass), drawn after `layers` so no grid line crosses it
/// (map furniture §1). rhizome keeps no empty order, so a map without furniture has none.
pub const FURNITURE: &str = "furniture";
/// The scene panel's map order, on the `/maps` category.
pub const MAPS: &str = "maps";

pub const ASPECTS: &[&str] = &["square", "4:3", "16:10", "16:9", "18:5", "77:108"];
/// The shapes made to be trimmed: Long and Page carry a bleed round them (epic 40), 1/72 of
/// the long side on each edge (`print::paper_trim`).
pub const TRIMMED_ASPECTS: &[&str] = &["18:5", "77:108"];
/// A paper's aspect when it says none.
pub const DEFAULT_ASPECT: &str = "16:10";
pub const ORIENTATIONS: &[&str] = &["pointy", "flat"];
pub const COORDINATES: &[&str] = &["none", "cells", "edges", "both"];
pub const COORDINATE_SCHEMES: &[&str] = &["chess", "numeric"];
pub const ROWS_FROM: &[&str] = &["top", "bottom"];
pub const PAGE_SIZES: &[&str] = &["a5", "a4"];
pub const PAGE_ORIENTATIONS: &[&str] = &["portrait", "landscape"];
/// The campaign's page when nothing is stored: A5 portrait with a 10 mm margin.
pub const DEFAULT_PAGE_SIZE: &str = "a5";
pub const DEFAULT_PAGE_ORIENTATION: &str = "portrait";
pub const DEFAULT_PAGE_MARGIN_MM: f64 = 10.0;
pub const LINE_STYLES: &[&str] = &["solid", "dashed", "dotted", "dash-dot"];
/// The 2025 `BaseTerrainType`.
pub const BASE_TYPES: &[&str] = &["water", "plains", "forest", "hills", "mountains"];
/// What a terrain edge draws on a terrain. Absent, its base type decides (`marks.rs`).
pub const SYMBOLS: &[&str] = &["none", "waves", "stones", "dots", "tufts"];
/// The 2025 `TerrainTrait`.
pub const TRAITS: &[&str] = &[
    "vast",
    "local",
    "sprawling",
    "corrupted",
    "toxic",
    "artificial",
    "ruined",
    "frozen",
    "burning",
    "radioactive",
    "dense",
    "sparse",
    "clustered",
    "magical",
    "haunted",
    "unstable",
];

const WHITE: [f64; 4] = [1.0, 1.0, 1.0, 1.0];
const BLACK: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

/// A layer kind: its type id and the base of its auto names ("Hex Noise 01").
pub struct LayerKind {
    pub id: &'static str,
    pub base: &'static str,
}

pub const HEX_NOISE: LayerKind = LayerKind {
    id: "hex-noise",
    base: "Hex Noise",
};
pub const FREEFORM: LayerKind = LayerKind {
    id: "freeform",
    base: "Freeform",
};
pub const OUTLINE: LayerKind = LayerKind {
    id: "outline",
    base: "Outline",
};
/// Every layer kind between the anchors.
pub const IMAGE: LayerKind = LayerKind {
    id: "image",
    base: "Image",
};
pub const LOCATIONS: LayerKind = LayerKind {
    id: "locations",
    base: "Locations",
};
pub const HATCH: LayerKind = LayerKind {
    id: "hatch",
    base: "Hatch",
};
pub const COAST: LayerKind = LayerKind {
    id: "coast",
    base: "Coast",
};
/// The wall round painted floor (epic 41).
pub const TERRAIN_EDGE: LayerKind = LayerKind {
    id: "terrain-edge",
    base: "Terrain Edge",
};
pub const LAYER_KINDS: [&LayerKind; 8] = [
    &HEX_NOISE,
    &FREEFORM,
    &OUTLINE,
    &IMAGE,
    &LOCATIONS,
    &HATCH,
    &COAST,
    &TERRAIN_EDGE,
];

/// How a location is marked on the map (epic 28); `symbol` waits for stickers (disco-08).
pub const LOCATION_MARKERS: &[&str] = &["number", "dot", "none"];
const LOCATION_MARKER_LABELS: &[(&str, &str)] =
    &[("number", "Number"), ("dot", "Dot"), ("none", "None")];
/// How a location's name sits on the map (Georg, 2026-10-28: all four, plain first).
pub const LABEL_STYLES: &[&str] = &["plain", "outline", "glow", "label"];
/// How a map's page is laid out (epic 32, Georg's sketch): where the map sits and where its key
/// goes. The map keeps its shape; the layout gives it its place and size. More as we go.
pub const MAP_LAYOUTS: &[&str] = &[
    "map-top",
    "map-top-2col",
    "map-top-3col",
    "map-bottom",
    "map-full",
    "map-outer",
    "map-inner",
    "map-band",
];
const MAP_LAYOUT_LABELS: &[(&str, &str)] = &[
    ("map-top", "Map on top, key below"),
    ("map-top-2col", "Map on top, key in two columns"),
    ("map-top-3col", "Map on top, key in three columns"),
    ("map-bottom", "Key on top, map below"),
    ("map-full", "Map alone, key on its own pages"),
    ("map-outer", "Map on the outer side, key beside it"),
    ("map-inner", "Map on the inner side, key beside it"),
    ("map-band", "Map in a band, key below"),
];
/// What kind of place a location is: for filtering, and for the legend later.
pub const LOCATION_CATEGORIES: &[&str] = &[
    "settlement",
    "stronghold",
    "dungeon",
    "ruin",
    "lair",
    "shrine",
    "landmark",
    "other",
];
/// Each location category's name, for the inspector and the key.
pub const LOCATION_CATEGORY_LABELS: &[(&str, &str)] = &[
    ("settlement", "Settlement"),
    ("stronghold", "Stronghold"),
    ("dungeon", "Dungeon"),
    ("ruin", "Ruin"),
    ("lair", "Lair"),
    ("shrine", "Shrine"),
    ("landmark", "Landmark"),
    ("other", "Other"),
];

pub const TITLE: LayerKind = LayerKind {
    id: "title",
    base: "Title",
};
pub const COMPASS: LayerKind = LayerKind {
    id: "compass",
    base: "Compass",
};
/// Every furniture kind: each lives in a map's `furniture`, never in `layers`.
pub const FURNITURE_KINDS: [&LayerKind; 2] = [&TITLE, &COMPASS];

/// The compass styles in the MVP (epic 24); the rest of disco-02 come later.
pub const COMPASS_STYLES: &[&str] = &["mark", "arrow", "cross", "rose"];
/// The compass label sets; `traveller` is left for later (epic 24, The cut).
pub const COMPASS_LABELS: &[&str] = &["cardinal", "north-only", "none"];

/// The label set a compass style starts with (disco-02, Styles): a style that points one way
/// shows only north.
pub fn compass_default_labels(style: &str) -> &'static str {
    match style {
        "cross" | "rose" => "cardinal",
        _ => "north-only",
    }
}

pub const HATCH_INKS: &[&str] = &["hex", "grid"];
pub const FRAMES: &[&str] = &["none", "rule", "double", "plate"];
pub const ALIGNS: &[&str] = &["left", "centre", "right"];
pub const ANCHORS: &[&str] = &[
    "top-left",
    "top-centre",
    "top-right",
    "bottom-left",
    "bottom-centre",
    "bottom-right",
];
/// The faces (map furniture §5): the map's sheet style picks one of these.
pub const FACES: &[&str] = &["condensed", "serif", "blackletter", "marker"];
/// A furniture node's face: `map` follows the map's (map furniture §3).
pub const FURNITURE_FACES: &[&str] = &["map", "condensed", "serif", "blackletter", "marker"];
/// The hands (drawing by hand): the map's sheet style picks one of these.
pub const HANDS: &[&str] = &["clean", "drawn", "scratched"];
/// A furniture node's hand: `map` follows the map's.
pub const FURNITURE_HANDS: &[&str] = &["map", "clean", "drawn", "scratched"];
const FACE_LABELS: &[(&str, &str)] = &[
    ("condensed", "Condensed"),
    ("serif", "Serif"),
    ("blackletter", "Blackletter"),
    ("marker", "Marker"),
];
const HAND_LABELS: &[(&str, &str)] = &[
    ("clean", "Clean"),
    ("drawn", "Drawn"),
    ("scratched", "Scratched"),
];

fn rgb(r: u8, g: u8, b: u8) -> [f64; 4] {
    [
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
        1.0,
    ]
}

/// The values every layer kind starts with. In `maps` with the anchors, so a map can hold them.
fn layer(id: &str, name: &str) -> NodeType {
    common(
        id,
        name,
        "layer",
        "What the layer is called in the layer list.",
    )
    .reference(super::views::ABOVE)
}

/// The values every furniture kind starts with: the layer's common values (map furniture §3).
fn furniture(id: &str, name: &str) -> NodeType {
    common(
        id,
        name,
        "furniture",
        "What it is called in the scene list.",
    )
}

/// The common values, in `maps`. The group tag is what the map's order check reads.
fn common(id: &str, name: &str, group: &str, name_help: &str) -> NodeType {
    NodeType::new(id)
        .in_categories(&["maps"])
        .group(group)
        .text("name", name)
        .described("Name", name_help)
        .bool("visible", true)
        .described("Visible", "Whether the layer is drawn.")
        .float("opacity", 0.0..=1.0, 1.0)
        .described(
            "Opacity",
            "How much of the layer shows through; 0 hides it, 1 draws it in full.",
        )
        .choice("blend", BLEND, "normal")
        .described("Blend", "How the layer mixes with the layers beneath it.")
        .choice_labels(BLEND_LABELS)
}

/// One outline path: corners as `{q, r, corner}` and whether it closes.
fn path() -> Shape {
    Shape::record([
        (
            "corners",
            Shape::list(Shape::record([
                ("q", Shape::Int),
                ("r", Shape::Int),
                // a hex corner index, 0 to 5
                ("corner", Shape::Int),
            ])),
        ),
        ("closed", Shape::Bool),
    ])
}

/// A chunk's `voxels`: a palette of whole voxels (`{terrainId, baseType?, color?}`) and a run-length string
/// over the 256 slots (see `voxels.rs`; the chunk check enforces the canonical encoding). A new
/// chunk is all empty.
fn chunk_voxels() -> ValueSpec {
    let voxel = Shape::record([
        ("terrainId", Shape::Text),
        ("baseType", Shape::optional(Shape::choice(BASE_TYPES))),
        ("color", Shape::optional(Shape::Colour)),
    ]);
    let mut spec = ValueSpec::shaped(
        "voxels",
        Shape::record([("palette", Shape::list(voxel)), ("cells", Shape::Text)]),
    );
    spec.default = rhizome_core::Value::Shaped(super::voxels::empty());
    spec
}

/// The 2025 `TerrainType`, as a record.
fn terrain() -> Shape {
    Shape::record([
        ("id", Shape::Text),
        ("baseType", Shape::choice(BASE_TYPES)),
        ("traits", Shape::list(Shape::choice(TRAITS))),
        ("name", Shape::Text),
        ("colour", Shape::Colour),
        ("description", Shape::optional(Shape::Text)),
        ("inkOnDark", Shape::optional(Shape::Bool)),
        ("symbol", Shape::optional(Shape::choice(SYMBOLS))),
    ])
}

pub fn declare(k: &mut Kinds) {
    k.category("campaign", Origin::Loaded)
        .category("maps", Origin::Loaded)
        .category("pages", Origin::Loaded)
        .category("themes", Origin::Loaded);

    k.kind(
        NodeType::new("campaign")
            .label("Campaign")
            .summary("The whole document: its maps, its settings and the notes that go with them.")
            .group("document")
            .category("document")
            .in_categories(&["campaign"])
            .text("name", "")
            .described("Name", "What you call the campaign.")
            .text("description", "")
            .described(
                "Description",
                "Notes about the campaign, such as its setting or premise.",
            )
            .choice("pageSize", PAGE_SIZES, DEFAULT_PAGE_SIZE)
            .described(
                "Page size",
                "The paper every map in the campaign is exported onto. A4 is A5 enlarged, so the map looks the same.",
            )
            .choice_labels(&[("a5", "A5"), ("a4", "A4")])
            .choice("pageOrientation", PAGE_ORIENTATIONS, DEFAULT_PAGE_ORIENTATION)
            .described(
                "Page orientation",
                "Whether the page is taller than it is wide, or wider than it is tall.",
            )
            .choice_labels(&[("portrait", "Portrait"), ("landscape", "Landscape")])
            .value(
                ValueSpec::float("pageMargin", 0.0..=40.0, DEFAULT_PAGE_MARGIN_MM)
                    .described(
                        "Page margin",
                        "The plain border around everything on a printed page.",
                    )
                    .unit("mm"),
            )
            .bool("bleed", false)
            .described(
                "Bleed",
                "Gives every page of an exported PDF 3 mm extra all round, for a printer to trim off. Off, the page ends at its finished size.",
            )
            .choice("booklet", super::booklet::BOOKLETS, "none")
            .described("Booklet", "A loose collection of maps, each printed on its own pages, or a booklet of pages: cover, pages, back.")
            .choice_labels(&[("none", "None, a collection of maps"), ("spine", "Spine booklet"), ("stapled", "Stapled pages")])
            .bool("doubleSided", true)
            .described("Double-sided", "Stapled pages printed on both sides, so pages are added in twos.")
            // A reference has no words of its own; `.described` would land on the value above.
            .reference("palette")
            .check(super::booklet::check_campaign),
    )
    .max_per_parent(1)
    .not_deletable()
    .not_duplicable();

    // paper and hexgrid sit under a map, so they share its category
    k.kind(
        NodeType::new("map")
            .label("Map")
            .summary("One hexmap in the campaign: a paper, a hex grid and the layers between them.")
            .group("document")
            .category("document")
            .in_categories(&["maps"])
            .text("name", "")
            .described("Name", "What you call the map.")
            .text("description", "")
            .described(
                "Description",
                "Notes about this map, such as the region it covers.",
            )
            .choice("layout", MAP_LAYOUTS, "map-top")
            .described("Layout", "Where the map sits on its page and where its key goes. The map keeps its shape; a long key runs on to more pages. A Long map turned to suit a side or band layout, and a Page map alone on a page turned the same way, run off the edge of the page. In a PDF, odd pages are right-hand ones and even pages left-hand, so the outer and inner sides change over with the page.")
            .choice_labels(MAP_LAYOUT_LABELS)
            .bool("visible", true)
            .described("Visible", "Whether the map is shown.")
            // The sheet style (map furniture §3): furniture left on `map` follows these.
            .choice("face", FACES, "condensed")
            .described("Face", "The lettering of every title left on Map: a condensed sans in capitals, an old atlas serif, blackletter, or a marker in capitals.")
            .choice_labels(FACE_LABELS)
            .choice("hand", HANDS, "clean")
            .described("Hand", "How every title left on Map is drawn: ruled, pen-drawn, or scratched in and gone over twice.")
            .choice_labels(HAND_LABELS)
            .shaped(super::views::HIDDEN, Shape::list(Shape::Text))
            .described(
                "Hidden layers",
                "In a view of another map, the layers of that map the view doesn't draw.",
            )
            .reference("palette")
            .reference(super::views::BASE)
            .check(|map| {
                let count = |t: &str| map.children().filter(|c| c.type_name() == t).count();
                let anchors = (count("paper"), count("hexgrid"));
                if super::views::is_view(map) {
                    super::views::check(map)?;
                    if anchors != (0, 0) {
                        return Err("a view has no paper or hexgrid of its own".into());
                    }
                } else if anchors != (1, 1) {
                    return Err("a map has exactly one paper and one hexgrid".into());
                }
                check_orders(map)
            }),
    );

    // Always drawn, so no `visible`, `opacity` or `blend`.
    k.kind(
        NodeType::new("paper")
            .label("Paper")
            .summary("The sheet the map is drawn on: a flat colour at the bottom of every map.")
            .group("layer")
            .category("background")
            .in_categories(&["maps"])
            .choice("aspect", ASPECTS, DEFAULT_ASPECT)
            .described(
                "Aspect",
                "The shape of the sheet, long side to short, turned by Orientation. Long is a strip or a band beside text and Page a whole page; both are drawn with 3 mm of bleed on A5.",
            )
            .choice_labels(&[("square", "Square"), ("4:3", "4:3"), ("16:10", "16:10"), ("16:9", "16:9"), ("18:5", "Long"), ("77:108", "Page")])
            .choice("orientation", &["landscape", "portrait"], "landscape")
            .described("Orientation", "Lying down, wider than tall, or standing up, taller than wide. A square has none.")
            .choice_labels(&[("landscape", "Landscape"), ("portrait", "Portrait")])
            .colour("color", WHITE)
            .described("Colour", "The colour of the paper.")
            .choice("textureBlend", &["normal", "multiply"], "multiply")
            .described(
                "Mix with paper",
                "How the image mixes with the paper colour: image only, or multiplied over the colour so the paper shows through its light parts.",
            )
            .choice_labels(&[("normal", "Image only"), ("multiply", "Multiply")])
            .choice("textureFit", &["cover", "contain", "repeat"], "cover")
            .described("Texture fit", "Cover fills the sheet and crops the edges, fit keeps the whole image inside, repeat tiles it.")
            .choice_labels(&[("cover", "Cover"), ("contain", "Fit"), ("repeat", "Repeat")])
            .float("textureScale", 0.05..=8.0, 1.0)
            .described("Texture scale", "How large the image is drawn; 1 is its fitted size. Repeat tiles it at its own size times this.")
            // the reference goes last: a `.described` after it would land on the value before
            .reference("texture"),
    )
    .max_per_parent(1)
    .not_deletable()
    .not_duplicable()
    .pinned_first(LAYERS);

    // Ranges are the 2025 sliders'; `size`, `lineWidth`, `dashLength`, `gapLength`, `misregistration`, `cornerJitter`, `noiseScale` and `inkScale` stop their travel at the max
    // but a typed value may go past it.
    k.kind(
        NodeType::new("hexgrid")
            .label("Hex Grid")
            .summary(
                "The hex grid drawn over the map, and the grid every other layer is laid out on.",
            )
            .group("layer")
            .category("grid")
            .in_categories(&["maps"])
            .text("name", "Hex Grid")
            .described("Name", "What the layer is called in the layer list.")
            .bool("visible", true)
            .described("Visible", "Whether the grid lines are drawn.")
            .float("opacity", 0.0..=1.0, 1.0)
            .described(
                "Opacity",
                "How much of the grid shows through; 0 hides it, 1 draws it in full.",
            )
            .choice("blend", BLEND, "normal")
            .described("Blend", "How the grid mixes with the layers beneath it.")
            .choice_labels(BLEND_LABELS)
            .value(
                ValueSpec::float("size", 8.0..=120.0, 24.0)
                    .soft_max()
                    .described(
                        "Hex size",
                        "The radius of one hex, from its centre to a corner.",
                    )
                    .unit("px"),
            )
            .choice("orientation", ORIENTATIONS, "pointy")
            .described(
                "Orientation",
                "Which way the hexes sit: a corner up, or a flat edge up.",
            )
            .choice_labels(&[("pointy", "Pointy-top"), ("flat", "Flat-top")])
            .colour("color", BLACK)
            .described(
                "Line colour",
                "The colour of the grid lines when the setting's isn't used.",
            )
            .bool("usePaletteColor", true)
            .described(
                "Setting colour",
                "Draw the lines in the setting's grid line colour instead of the colour above.",
            )
            .float("alpha", 0.0..=1.0, 1.0)
            .described(
                "Line strength",
                "How solid the grid lines are, on top of the layer's opacity.",
            )
            .value(
                ValueSpec::float("lineWidth", 1.0..=8.0, 1.0)
                    .soft_max()
                    .described("Line width", "How thick the grid lines are.")
                    .unit("px"),
            )
            .bool("hairline", false)
            .described(
                "Hairline",
                "Always the thinnest line the output can draw: one screen pixel at any zoom, one pixel of the 300 dpi export on paper. Line width and width noise don't apply.",
            )
            .choice("lineStyle", LINE_STYLES, "solid")
            .described(
                "Line style",
                "Whether the grid lines are unbroken, dashed, dotted, or dashes and dots in turn.",
            )
            .choice_labels(&[
                ("solid", "Solid"),
                ("dashed", "Dashed"),
                ("dotted", "Dotted"),
                ("dash-dot", "Dash-dot"),
            ])
            .value(
                ValueSpec::float("dashLength", 1.0..=20.0, 4.0)
                    .soft_max()
                    .described(
                        "Dash length",
                        "How long each dash is, in line widths. Each edge stretches the pattern slightly so it fits whole repeats.",
                    ),
            )
            .value(
                ValueSpec::float("gapLength", 0.5..=20.0, 2.0)
                    .soft_max()
                    .described(
                        "Gap length",
                        "The empty space between dashes and dots, in line widths.",
                    ),
            )
            .text("seed", "grid")
            .described(
                "Seed",
                "The text the grid's misregistration and corner jitter grow from; the same seed always gives the same grid.",
            )
            .value(
                ValueSpec::float("misregistration", 0.0..=12.0, 0.0)
                    .soft_max()
                    .described(
                        "Misregistration",
                        "How far the whole grid sits off the paper, as if printed out of register. The seed picks the direction.",
                    )
                    .unit("px"),
            )
            .value(
                ValueSpec::float("cornerJitter", 0.0..=8.0, 0.0)
                    .soft_max()
                    .described(
                        "Corner jitter",
                        "How far each corner of the grid wanders from its place, up to this distance. The lines stay joined but go irregular.",
                    )
                    .unit("px"),
            )
            .float("widthNoise", 0.0..=1.0, 0.0)
            .described(
                "Width noise",
                "How much the line swells and thins along its length, like a pen with uneven pressure. At 1 it goes from almost nothing to double its width. Solid lines only.",
            )
            .value(
                ValueSpec::float("noiseScale", 2.0..=200.0, 24.0)
                    .soft_max()
                    .described(
                        "Noise scale",
                        "The length of one swell along the line. Solid lines only.",
                    )
                    .unit("px"),
            )
            .bool("joinCorners", true)
            .described(
                "Join at corners",
                "Make the lines that meet at a corner the same width there, so they join cleanly. Off, each line has its own swells and widths jump at corners. Solid lines only.",
            )
            .float("inkNoise", 0.0..=1.0, 0.0)
            .described(
                "Ink noise",
                "How uneven the ink is: patches where the line is stronger and weaker, with a fine grain over them, like a print with uneven ink. It never goes lighter than the line's colour at full strength, and some ink always remains.",
            )
            .value(
                ValueSpec::float("inkScale", 4.0..=400.0, 40.0)
                    .soft_max()
                    .described(
                        "Ink scale",
                        "The size of one patch of stronger or weaker ink.",
                    )
                    .unit("px"),
            )
            .choice("coordinates", COORDINATES, "none")
            .described(
                "Coordinates",
                "Whether the map prints its hexes' names: in every hex, as letters and numbers on a border round the map, or both. The border covers the map's outer strip and moves nothing.",
            )
            .choice_labels(&[
                ("none", "None"),
                ("cells", "In every hex"),
                ("edges", "On the border"),
                ("both", "Both"),
            ])
            .choice("coordinateScheme", COORDINATE_SCHEMES, "chess")
            .described(
                "Naming",
                "How hexes are named: a letter for the column and a number for the row (C4), or two numbers together (0304).",
            )
            .choice_labels(&[("chess", "Letter and number (C4)"), ("numeric", "Numbers (0304)")])
            .int("startColumn", 1..=999, 1)
            .described(
                "First column",
                "The number of the leftmost column; 3 makes it C. A map that carries on from another starts where that one stopped.",
            )
            .int("startRow", 1..=999, 1)
            .described(
                "First row",
                "The number of the first row: the top one, or the bottom one when rows count up.",
            )
            .choice("rowsFrom", ROWS_FROM, "top")
            .described(
                "Count rows from",
                "Whether row numbers run down the map from the top, or up it from the bottom.",
            )
            .choice_labels(&[("top", "Top"), ("bottom", "Bottom")])
            .int("coordinateEvery", 1..=10, 1)
            .described(
                "Label every",
                "Which columns and rows the border labels: 1 labels each, 5 every fifth. Names in the hexes are all printed.",
            ),
    )
    .max_per_parent(1)
    .not_deletable()
    .not_duplicable()
    .pinned_last(LAYERS);

    // The layer family between the anchors: each kind its own schema, all starting with the
    // same common values. Its chunks are `chunk` nodes below.
    k.kind(
        layer(HEX_NOISE.id, HEX_NOISE.base)
            .label("Hex Noise")
            .summary("Fills hexes from smooth noise, as greys to shape a landmass or as terrain colour.")
            .category("generator")
            .text("seed", "seed")
            .described("Seed", "The text the noise grows from; the same seed always gives the same pattern.")
            .float("frequency", 0.01..=5.0, 0.15)
            .described("Frequency", "How fast the noise changes from hex to hex; higher gives smaller, busier patches.")
            .float("offsetX", -1000.0..=1000.0, 0.0)
            .described("Offset X", "Slides the noise sideways without changing its shape.")
            .float("offsetY", -1000.0..=1000.0, 0.0)
            .described("Offset Y", "Slides the noise up or down without changing its shape.")
            .float("intensity", 0.0..=1.0, 1.0)
            .described("Intensity", "How bright the grey is in shape mode; 0 is black.")
            .float("gamma", 0.1..=5.0, 1.0)
            .described("Gamma", "Bends the noise towards its low or high end; 1 leaves it as it is.")
            .float("min", 0.0..=1.0, 0.0)
            .described("Minimum", "Hexes whose noise is below this are left empty.")
            .float("max", 0.0..=1.0, 1.0)
            .described("Maximum", "Hexes whose noise is above this are left empty.")
            .choice("mode", &["shape", "paint"], "shape")
            .described("Mode", "Shape fills hexes with grey for use as a mask; paint fills them with terrain colour.")
            .choice_labels(&[("shape", "Shape"), ("paint", "Paint")])
            .text("terrain", "")
            .described("Terrain", "The setting's terrain painted in paint mode; empty paints its first."),
    );
    // The texture is a file reference kept as written (family requirement "No embedded
    // assets"); the rest are the 2025 texture-fill settings.
    k.kind(
        layer(FREEFORM.id, FREEFORM.base)
            .label("Freeform")
            .summary("Hexes you paint by hand, each filled with a terrain from the setting.")
            .category("painting")
            .choice("renderMode", &["paint", "texture-fill"], "paint")
            .described("Render mode", "Paint fills each painted hex with its terrain colour; texture fill shows an image through the painted hexes.")
            .choice_labels(&[("paint", "Paint"), ("texture-fill", "Texture fill")])
            .reference("texture")
            .bool("textureFillInvert", false)
            .described("Invert fill", "Show the image everywhere except the painted hexes.")
            .float("textureOffsetX", -1000.0..=1000.0, 0.0)
            .described("Texture offset X", "Slides the image sideways.")
            .float("textureOffsetY", -1000.0..=1000.0, 0.0)
            .described("Texture offset Y", "Slides the image up or down.")
            .float("textureScale", 0.05..=8.0, 1.0)
            .described("Texture scale", "How large the image is drawn; 1 is its fitted size.")
            .float("textureRotation", -180.0..=180.0, 0.0)
            .described("Texture rotation", "Turns the image about the middle of the map.")
            .unit("°")
            .choice("textureTiling", &["stretch", "fit", "repeat"], "stretch")
            .described("Texture tiling", "Stretch fills the map, fit keeps the image's proportions, repeat tiles it.")
            .choice_labels(&[("stretch", "Stretch"), ("fit", "Fit"), ("repeat", "Repeat")])
            .choice(
                "textureOverlayMode",
                &["normal", "overlay", "screen", "multiply"],
                "normal",
            )
            .described(
                "Mix with terrain",
                "How the image mixes with the painted hexes' terrain colours: image only, or the colours with the image's grain. Not used with Invert fill, where nothing painted is under the image.",
            )
            .choice_labels(&[
                ("normal", "Image only"),
                ("overlay", "Overlay"),
                ("screen", "Screen"),
                ("multiply", "Multiply"),
            ]),
    );
    k.kind(
        layer(OUTLINE.id, OUTLINE.base)
            .label("Outline")
            .summary("Lines drawn along hex edges, for coasts, borders and roads.")
            .category("lines")
            .shaped("paths", Shape::list(path()))
            .described(
                "Paths",
                "The lines drawn, each a run of hex corners, open or closed.",
            )
            // the 2025 default stroke, #f8f5e5
            .colour("strokeColor", rgb(0xf8, 0xf5, 0xe5))
            .described("Stroke colour", "The colour of every line on the layer.")
            .value(
                ValueSpec::float("strokeWidth", 1.0..=12.0, 4.0)
                    .described("Stroke width", "How thick the lines are.")
                    .unit("px"),
            )
            .choice("strokePattern", &["solid", "dashed", "dotted"], "solid")
            .described(
                "Stroke pattern",
                "Whether the lines are unbroken, dashed or dotted.",
            )
            .choice_labels(&[
                ("solid", "Solid"),
                ("dashed", "Dashed"),
                ("dotted", "Dotted"),
            ])
            .float("roughness", 0.0..=1.0, 0.0)
            .described(
                "Roughness",
                "How far the corners wander off the grid, for a hand-drawn line; 0 is exact.",
            ),
    );

    // The image is a file reference kept as written, like the textures; it goes last so no
    // `.described` lands on the value before it.
    k.kind(
        layer(IMAGE.id, IMAGE.base)
            .label("Image")
            .summary("A picture from a file laid over the map, for stains, paper grain or a scanned drawing.")
            .category("painting")
            .choice("fit", &["cover", "contain", "repeat"], "cover")
            .described("Fit", "Cover fills the paper and crops the edges, fit shows the whole picture, repeat tiles it.")
            .choice_labels(&[("cover", "Cover"), ("contain", "Fit"), ("repeat", "Repeat")])
            .float("scale", 0.05..=8.0, 1.0)
            .described("Scale", "How large the picture is drawn; 1 is its fitted size.")
            .float("offsetX", -1000.0..=1000.0, 0.0)
            .described("Offset X", "Slides the picture sideways.")
            .float("offsetY", -1000.0..=1000.0, 0.0)
            .described("Offset Y", "Slides the picture up or down.")
            .float("rotation", -180.0..=180.0, 0.0)
            .described("Rotation", "Turns the picture about the middle of the paper.")
            .unit("°")
            .reference("file"),
    );

    // The title cartouche (epic 23 story 1, disco-03). Draws in the grid's ink on the paper's
    // colour, which the frame projection resolves; no colour of its own (map furniture §3).
    k.kind(
        furniture(TITLE.id, TITLE.base)
            .label("Title")
            .summary("The map's title in a box, with an optional subtitle and credit line, printed over the grid.")
            .category("furniture")
            .text("title", "")
            .described("Title", "The words printed as the title. Blank prints the map's name, so renaming the map changes it.")
            .text("subtitle", "")
            .described("Subtitle", "A second line under the title, in an italic serif at half its size. Blank leaves it out.")
            .text("credit", "")
            .described("Credit", "A small third line in a typewriter face, such as who surveyed the map and when. Blank leaves it out.")
            .choice("frame", FRAMES, "rule")
            .described("Frame", "What is drawn around the lines: nothing, a ruled box, a double rule, or a solid plate with the lines reversed out of it.")
            .choice_labels(&[
                ("none", "None"),
                ("rule", "Rule"),
                ("double", "Double"),
                ("plate", "Plate"),
            ])
            .choice("align", ALIGNS, "centre")
            .described("Align", "Where the lines sit within the box.")
            .choice_labels(&[("left", "Left"), ("centre", "Centre"), ("right", "Right")])
            .value(
                ValueSpec::float("titleSize", 12.0..=120.0, 30.0)
                    .soft_max()
                    .described("Title size", "How tall the title is. The subtitle is half of it and the credit a third.")
                    .unit("px"),
            )
            .choice("anchor", ANCHORS, "top-left")
            .described("Anchor", "Which corner or edge of the paper the title sits at.")
            .choice_labels(&[
                ("top-left", "Top left"),
                ("top-centre", "Top centre"),
                ("top-right", "Top right"),
                ("bottom-left", "Bottom left"),
                ("bottom-centre", "Bottom centre"),
                ("bottom-right", "Bottom right"),
            ])
            .value(
                ValueSpec::float("inset", 0.0..=200.0, 24.0)
                    .described("Inset", "How far the title sits in from the paper's edges.")
                    .unit("px"),
            )
            .bool("backing", true)
            .described("Backing", "A plain plate in the paper's colour behind the title, so busy terrain doesn't show through it.")
            .choice("face", FURNITURE_FACES, "map")
            .described("Face", "The lettering of the title. Map follows the map's face.")
            .choice_labels(&[("map", "Map")])
            .choice_labels(FACE_LABELS)
            .choice("hand", FURNITURE_HANDS, "map")
            .described("Hand", "How the frame is drawn and the lines lean. Map follows the map's hand.")
            .choice_labels(&[("map", "Map")])
            .choice_labels(HAND_LABELS),
    );

    // The compass (epic 24 story 1, disco-02). Like the title, it draws in the grid's ink on the
    // paper's colour; the frame projection resolves its words. `compass.set-style` changes
    // `style` and resets `labels` in one step.
    k.kind(
        furniture(COMPASS.id, COMPASS.base)
            .label("Compass")
            .summary("A compass that shows where north is, printed over the grid.")
            .category("furniture")
            .choice("style", COMPASS_STYLES, "mark")
            .described("Style", "How the compass is drawn: a plain cross with a crossbar, a split arrow, four split points, or a rose of four long and four short points in a ring. Changing it also sets Labels to the style's own.")
            .choice_labels(&[("mark", "Mark"), ("arrow", "Arrow"), ("cross", "Cross"), ("rose", "Rose")])
            .choice("labels", COMPASS_LABELS, compass_default_labels("mark"))
            .described("Labels", "Which directions are named: all four, north only, or none. Mark and Arrow point one way, so they only ever name north.")
            .choice_labels(&[
                ("cardinal", "N, E, S, W"),
                ("north-only", "North only"),
                ("none", "None"),
            ])
            .text("labelN", "")
            .described("North word", "A word to print for north instead of N. Blank prints N.")
            .text("labelE", "")
            .described("East word", "A word to print for east instead of E. Blank prints E.")
            .text("labelS", "")
            .described("South word", "A word to print for south instead of S. Blank prints S.")
            .text("labelW", "")
            .described("West word", "A word to print for west instead of W. Blank prints W.")
            .value(
                ValueSpec::float("north", -180.0..=180.0, 0.0)
                    .described("North", "Where north points, turned clockwise from straight up. The labels stay upright.")
                    .unit("°"),
            )
            .value(
                ValueSpec::float("size", 16.0..=400.0, 160.0)
                    .described("Size", "How wide the compass is: the disc behind it, edge to edge.")
                    .unit("px"),
            )
            .value(
                ValueSpec::float("points", 0.2..=1.2, 0.75)
                    .described("Points", "How far the points reach within the disc: 1 reaches its edge, more runs past it. The labels sit just outside the points."),
            )
            .choice("anchor", ANCHORS, "top-right")
            .described("Anchor", "Which corner or edge of the paper the compass sits at.")
            .choice_labels(&[
                ("top-left", "Top left"),
                ("top-centre", "Top centre"),
                ("top-right", "Top right"),
                ("bottom-left", "Bottom left"),
                ("bottom-centre", "Bottom centre"),
                ("bottom-right", "Bottom right"),
            ])
            .value(
                ValueSpec::float("inset", 0.0..=200.0, 24.0)
                    .described("Inset", "How far the compass sits in from the paper's edges.")
                    .unit("px"),
            )
            .bool("backing", true)
            .described("Backing", "A plain disc in the paper's colour behind the compass, so busy terrain doesn't show through it.")
            .bool("ring", true)
            .described("Ring", "A line round the disc, drawn in the compass's hand.")
            .choice("face", FURNITURE_FACES, "map")
            .described("Face", "The lettering of the labels. Map follows the map's face.")
            .choice_labels(&[("map", "Map")])
            .choice_labels(FACE_LABELS)
            .choice("hand", FURNITURE_HANDS, "map")
            .described("Hand", "How the compass is drawn and its labels lean. Map follows the map's hand.")
            .choice_labels(&[("map", "Map")])
            .choice_labels(HAND_LABELS),
    );

    // Hatch (epic 35): marks over the hexes painted on its source freeform layer. Drawn in
    // story 3b; Variation comes in story 4.
    k.kind(
        layer(HATCH.id, HATCH.base)
            .label("Hatch")
            .summary("Pen hatching over the hexes painted on a freeform layer: lines, dashes, dots or crosses by terrain.")
            .category("painting")
            .choice("ink", HATCH_INKS, "hex")
            .described("Ink", "What colour the marks are: each hex's own colour, moved by Ink shade, or the grid's ink, as the title and compass print in.")
            .choice_labels(&[("hex", "Hex colour"), ("grid", "Grid ink")])
            .float("inkShade", -0.5..=0.5, -0.2)
            .described("Ink shade", "How far the ink moves from the hex colour: negative is darker, positive lighter. Applies when Ink is Hex colour.")
            .float("density", 0.25..=4.0, 1.0)
            .described("Density", "How close the marks sit; 1 is the terrain's own spacing, 2 is twice as many.")
            .float("variation", 0.0..=1.0, 0.5)
            .described("Variation", "How much each line, cross or dot differs in shade from the next, as if inked one by one: 0 is every mark the same.")
            .shaped(
                super::hatch::EXCLUDED,
                Shape::list(Shape::record([("q", Shape::Int), ("r", Shape::Int)])),
            )
            .described(
                "Hexes taken out",
                "Hexes the Erase tool took out of the hatching; Paint puts them back. Empty hatches every painted hex.",
            )
            // the reference goes last: a `.described` after it would land on the value before
            .reference(super::hatch::SOURCE)
            .check(super::hatch::check),
    );

    // Coast (epic 36): the smooth line between the land and sea painted on its source, and the
    // fills that stop at it, with its ripples, tide lines and cliffs. `coast.rs` derives it.
    k.kind(
        layer(COAST.id, COAST.base)
            .label("Coast")
            .summary("A smooth coast line over a freeform layer, with land and sea filled right up to it.")
            .category("painting")
            .shaped(super::coast::INSIDE, Shape::list(Shape::Text))
            .described("Land", "The terrains that are dry at high water.")
            .shaped(super::coast::FLATS, Shape::list(Shape::Text))
            .described("Flats", "The terrains uncovered at low water. The coast line is then the low-water edge.")
            .text(super::coast::SEA, "")
            .described("Sea", "The terrain that fills everything outside the land and flats. Blank: each hex keeps its own.")
            .text(super::coast::CLIFFS, "")
            .described("Cliffs", "The terrain that drops to the water: hachures where the coast runs past it. Blank: every shore is a beach.")
            .float(super::coast::LOOSE, 0.0..=1.0, super::field::LOOSENESS)
            .described("Looseness", "How loosely the line follows the painted hexes: 0 keeps close to their steps, 1 sweeps past them. A hex’s centre always stays on its own side.")
            .choice(super::coast::WAVES, super::coast::WAVE_STYLES, "ripple")
            .described("Waves", "The lines out to sea, following the coast and fading as they go.")
            .choice_labels(&[("ripple", "Ripples"), ("none", "None")])
            // the reference goes last: a `.described` after it would land on the value before
            .reference(super::coast::SOURCE)
            .check(super::coast::check),
    );

    // Terrain edge (epic 41): the wall round painted floor, on a pale band over what is outside.
    // `coast.rs` derives it.
    k.kind(
        layer(TERRAIN_EDGE.id, TERRAIN_EDGE.base)
            .label("Terrain Edge")
            .summary("A heavy wall round painted floor, on a pale band over whatever is painted outside.")
            .category("painting")
            .shaped(super::coast::INSIDE, Shape::list(Shape::Text))
            .described("Floor", "The terrains inside the wall. The rest of the source layer lies outside it.")
            // the reference goes last: a `.described` after it would land on the value before
            .reference(super::coast::SOURCE)
            .check(super::coast::check),
    );

    // Locations (epic 28, first slice): a layer of named places, each a `location` child listed
    // in the layer's `locations` order. Numbers are resolved by the frame projection.
    k.kind(
        layer(LOCATIONS.id, LOCATIONS.base)
            .label("Locations")
            .summary("Named places on the map, numbered for the key: keeps, wells, fords, lairs.")
            .category("markers")
            .choice("marker", LOCATION_MARKERS, "number")
            .described("Marker", "How each location is marked: its number in a ring, a dot, or nothing but its name.")
            .choice_labels(LOCATION_MARKER_LABELS)
            .bool("showLabels", true)
            .described("Names", "Print each location's name beside its marker.")
            .choice("labelStyle", LABEL_STYLES, "plain")
            .described("Name style", "How a name sits on the map: plain ink, outlined in the paper's colour, a soft glow of paper behind it so it reads over dark ground, or on a small paper label.")
            .choice_labels(&[
                ("plain", "Plain"),
                ("outline", "Outline"),
                ("glow", "Glow"),
                ("label", "Label"),
            ])
            .float("size", 0.5..=4.0, 1.0)
            .described("Size", "How big the markers and names are; 1 fits a hex.")
            .bool("numbered", true)
            .described("Numbered", "Count this layer's locations in the map's numbering. Off, they keep their names but take no number.")
            .bool("listed", true)
            .described("In the Key", "List this layer's places in the map's key. Off, they take no entry and no number, for doors, stairs and furniture.")
            .choice("face", FURNITURE_FACES, "map")
            .described("Face", "The lettering of the names and numbers. Map follows the map's face.")
            .choice_labels(&[("map", "Map")])
            .choice_labels(FACE_LABELS),
    );
    k.kind(
        NodeType::new("location")
            .label("Location")
            .summary("One named place on the map: a hex, its name and what is there.")
            .group("object")
            .in_categories(&["maps"])
            .text("name", "Location")
            .described("Name", "Printed beside the marker and in the key.")
            .text("note", "")
            .described(
                "Note",
                "A short second line printed under the name: \"ford, deep in spring\".",
            )
            .text("description", "")
            .described(
                "Description",
                "Who holds it, what waits there: for the key and for you.",
            )
            .choice("category", LOCATION_CATEGORIES, "landmark")
            .described("Category", "What kind of place it is.")
            .choice_labels(LOCATION_CATEGORY_LABELS)
            .float("size", 0.5..=3.0, 1.0)
            .described("Size", "Its marker and name against the layer's size: 2 for a city among villages.")
            .shaped(
                "hexes",
                Shape::list(Shape::record([("q", Shape::Int), ("r", Shape::Int)])),
            )
            .described(
                "Hexes",
                "Where it is: one hex for a place, several for an area.",
            )
            .bool("visible", true)
            .described(
                "Visible",
                "Whether the place is drawn. Off, it is gone from the map and the printed key; the other places keep their numbers.",
            )
            .bool("hidden", false)
            .described(
                "Hidden",
                "A secret for the map's owner: dashed and faint in the window, left out of an export.",
            )
            // the reference goes last: a `.described` after it would land on the value before
            .reference("icon")
            .check(super::locations::check_location),
    );

    // A booklet's page (epic 32 story 3), in `/pages` and its `pages` order; it shows at most
    // one map, which is on no other page.
    k.kind(
        NodeType::new("page")
            .label("Page")
            .summary("One page of a booklet: the cover, a page between or the back, any of which may show a map.")
            .group("document")
            .in_categories(&["pages"])
            .text("name", "Page")
            .described("Name", "What you call the page.")
            .choice("layout", MAP_LAYOUTS, "map-top")
            .described("Layout", "Where this page's map sits and where its key goes. It starts as the map's own layout when the map is put on the page. In a PDF, odd pages are right-hand ones and even pages left-hand, so the outer and inner sides change over with the page.")
            .choice_labels(MAP_LAYOUT_LABELS)
            .reference(super::booklet::MAP)
            .check(super::booklet::check_page),
    )
    // pages are alike; Add Pages adds the type's step, which a copy after the back would break
    .not_duplicable();

    // One 16x16 block of a freeform layer's voxel grid, present only where painted. Named
    // `<cq>_<cr>` (floor of q and r over 16); `voxels` is a palette and run-length cells, row-major.
    k.kind(
        NodeType::new("chunk")
            .label("Chunk")
            .summary("A 16 by 16 block of a freeform or disconnected hatch layer's hexes; kept in the file, never added by hand.")
            .group("internal")
            .in_categories(&["maps"])
            .value(chunk_voxels().described("Voxels", "The block's hexes as a palette of terrains and a run-length string of which slot holds which."))
            .check(super::freeform::check_chunk),
    )
    .not_duplicable();

    // The built-in catalogue is the nine 2025 settings; `palette.use` points followers at themes.
    k.kind(
        NodeType::new("palette")
            .label("Setting")
            .summary("The world a map is drawn in: its terrains and their colours, for the maps that follow it.")
            .group("theme")
            .category("colour")
            .in_categories(&["themes"])
            .text("name", "")
            .described("Name", "What the setting is called.")
            .text("description", "")
            .described("Description", "A line on the world the setting gives a map.")
            .colour("gridLine", BLACK)
            .described("Grid line", "The colour of the hex grid lines when a grid follows the setting.")
            .colour("primary", BLACK)
            .described("Primary", "The setting's main colour.")
            .colour("secondary", BLACK)
            .described("Secondary", "The setting's second colour.")
            .colour("accent", BLACK)
            .described("Accent", "The setting's highlight colour.")
            .colour("background", WHITE)
            .described("Background", "The setting's background colour.")
            .colour("ink", BLACK)
            .described("Ink", "The ink of furniture, names and symbols; left unset, the grid line's colour.")
            .colour("inkOnDark", WHITE)
            .described("Ink on dark", "The ink over the terrains marked dark; left unset, the background's colour.")
            .colour("water", BLACK)
            .described("Water", "The setting's water colour; left unset, that of its first water terrain.")
            .shaped("terrains", Shape::list(terrain()))
            .described("Terrains", "The terrains painted with this setting: each a name, a base type, traits and a colour."),
    )
    .presets(super::palette::PaletteAggregate)
    .catalogue(super::palette::catalogue());
}

/// Each of a map's orders holds only its own family: layer kinds and the anchors in `layers`,
/// furniture in `furniture` (map furniture §1). On the map's check, so no edit, raw or by
/// command, can move a title under the grid or a layer over it.
fn check_orders(map: &rhizome_core::Node<'_>) -> Result<(), String> {
    for (order, group) in [(LAYERS, "layer"), (FURNITURE, "furniture")] {
        for n in map.order(order) {
            if n.node_type().and_then(|t| t.group_tag()) != Some(group) {
                return Err(format!("a {} can't go in `{order}`", n.type_name()));
            }
        }
    }
    Ok(())
}

/// The common layer blend modes (design: Values, "every layer kind except `paper`").
pub const BLEND: &[&str] = &[
    "normal", "multiply", "screen", "overlay", "darken", "lighten",
];
const BLEND_LABELS: &[(&str, &str)] = &[
    ("normal", "Normal"),
    ("multiply", "Multiply"),
    ("screen", "Screen"),
    ("overlay", "Overlay"),
    ("darken", "Darken"),
    ("lighten", "Lighten"),
];
