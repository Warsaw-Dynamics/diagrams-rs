/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
//! Translated from Graphviz 16.1.0, common/shapes.c., and from common/utils.c what sets up nodes and edges.
mod clip;
mod corners;
pub mod draw;
pub(crate) mod ellipse;
pub mod geom;
mod poly;
mod port;
mod record;
pub(crate) mod utils;

use std::cell::RefCell;
use std::sync::Arc;

use crate::arrows::find_unknown_arrow;
use crate::graph::{AttrKind, Gv, GvResult, Obj};
use crate::label::{Charset, FontInfo, LabelEnv, LabelKind, LabelObject, encode, make_label};
use crate::model::*;
pub(crate) use clip::shape_clip;
pub(crate) use corners::round_corners;
use draw::Drawing;
use geom::{ccwrotatepf, inch2ps, max_macro, min_macro, pointf, ps2inch};
use port::chk_port;
pub(crate) use port::resolve_port;
pub use utils::{AttrValue, Attrs};
use utils::{agget, late_double, late_int, late_mapbool, late_nnstring, lossy, mapbool};

/// Space in points around labels and between peripheries.
pub(crate) const GAP: f64 = 4.0;

/// "PAD"
pub(crate) fn pad(d: Pointf) -> Pointf {
    pointf(d.x + 4.0 * GAP, d.y + 2.0 * GAP)
}

/// Values of "PolygonStyle::shape": shapes that are drawn as something else than their polygon.
pub mod special {
    pub const NONE: u8 = 0;
    pub const DOGEAR: u8 = 1;
    pub const TAB: u8 = 2;
    pub const FOLDER: u8 = 3;
    pub const BOX3D: u8 = 4;
    pub const COMPONENT: u8 = 5;
    pub const PROMOTER: u8 = 6;
    pub const CDS: u8 = 7;
    pub const TERMINATOR: u8 = 8;
    pub const UTR: u8 = 9;
    pub const PRIMERSITE: u8 = 10;
    pub const RESTRICTIONSITE: u8 = 11;
    pub const FIVEPOVERHANG: u8 = 12;
    pub const THREEPOVERHANG: u8 = 13;
    pub const NOVERHANG: u8 = 14;
    pub const ASSEMBLY: u8 = 15;
    pub const SIGNATURE: u8 = 16;
    pub const INSULATOR: u8 = 17;
    pub const RIBOSITE: u8 = 18;
    pub const RNASTAB: u8 = 19;
    pub const PROTEASESITE: u8 = 20;
    pub const PROTEINSTAB: u8 = 21;
    pub const RPROMOTER: u8 = 22;
    pub const RARROW: u8 = 23;
    pub const LARROW: u8 = 24;
    pub const LPROMOTER: u8 = 25;
    pub const CYLINDER: u8 = 26;
}

pub(crate) const NO_STYLE: PolygonStyle = PolygonStyle {
    filled: false,
    radial: false,
    rounded: false,
    diagonals: false,
    auxlabels: false,
    invisible: false,
    striped: false,
    dotted: false,
    dashed: false,
    wedged: false,
    underline: false,
    fixedshape: false,
    shape: special::NONE,
};

/// Shapes with their own way to make vertices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum VertexGenerator {
    #[default]
    None,
    Star,
    Cylinder,
}

/// "polygon_t" of a kind of shape.
#[derive(Debug)]
struct PolygonDesc {
    regular: bool,
    peripheries: usize,
    /// 0 when the node says how many.
    sides: usize,
    orientation: f64,
    distortion: f64,
    skew: f64,
    option: PolygonStyle,
    generator: VertexGenerator,
}

impl PolygonDesc {
    const EMPTY: Self = Self {
        regular: false,
        peripheries: 0,
        sides: 0,
        orientation: 0.0,
        distortion: 0.0,
        skew: 0.0,
        option: NO_STYLE,
        generator: VertexGenerator::None,
    };

    fn to_model(&self) -> Polygon {
        Polygon {
            regular: self.regular,
            peripheries: self.peripheries,
            sides: self.sides,
            orientation: self.orientation,
            distortion: self.distortion,
            skew: self.skew,
            option: self.option,
            vertices: Vec::new(),
            desc: match self.generator {
                VertexGenerator::None => None,
                VertexGenerator::Star => Some(PolyDesc::Star),
                VertexGenerator::Cylinder => Some(PolyDesc::Cylinder),
            },
        }
    }
}

static P_POLYGON: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 0,
    ..PolygonDesc::EMPTY
};
static P_ELLIPSE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 1,
    ..PolygonDesc::EMPTY
};
static P_CIRCLE: PolygonDesc = PolygonDesc {
    regular: true,
    peripheries: 1,
    sides: 1,
    ..PolygonDesc::EMPTY
};
static P_EGG: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 1,
    distortion: -0.3,
    ..PolygonDesc::EMPTY
};
static P_TRIANGLE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 3,
    ..PolygonDesc::EMPTY
};
static P_BOX: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    ..PolygonDesc::EMPTY
};
static P_SQUARE: PolygonDesc = PolygonDesc {
    regular: true,
    peripheries: 1,
    sides: 4,
    ..PolygonDesc::EMPTY
};
static P_PLAINTEXT: PolygonDesc = PolygonDesc {
    peripheries: 0,
    sides: 4,
    ..PolygonDesc::EMPTY
};
static P_PLAIN: PolygonDesc = PolygonDesc {
    peripheries: 0,
    sides: 4,
    ..PolygonDesc::EMPTY
};
static P_DIAMOND: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    orientation: 45.0,
    ..PolygonDesc::EMPTY
};
static P_TRAPEZIUM: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    distortion: -0.4,
    ..PolygonDesc::EMPTY
};
static P_PARALLELOGRAM: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    skew: 0.6,
    ..PolygonDesc::EMPTY
};
static P_HOUSE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 5,
    distortion: -0.64,
    ..PolygonDesc::EMPTY
};
static P_PENTAGON: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 5,
    ..PolygonDesc::EMPTY
};
static P_HEXAGON: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 6,
    ..PolygonDesc::EMPTY
};
static P_SEPTAGON: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 7,
    ..PolygonDesc::EMPTY
};
static P_OCTAGON: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 8,
    ..PolygonDesc::EMPTY
};
static P_NOTE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::DOGEAR,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_TAB: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::TAB,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_FOLDER: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::FOLDER,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_BOX3D: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::BOX3D,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_COMPONENT: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::COMPONENT,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_UNDERLINE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        underline: true,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_CYLINDER: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 19,
    option: PolygonStyle {
        shape: special::CYLINDER,
        ..NO_STYLE
    },
    generator: VertexGenerator::Cylinder,
    ..PolygonDesc::EMPTY
};
static P_DOUBLECIRCLE: PolygonDesc = PolygonDesc {
    regular: true,
    peripheries: 2,
    sides: 1,
    ..PolygonDesc::EMPTY
};
static P_INVTRIANGLE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 3,
    orientation: 180.0,
    ..PolygonDesc::EMPTY
};
static P_INVTRAPEZIUM: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    orientation: 180.0,
    distortion: -0.4,
    ..PolygonDesc::EMPTY
};
static P_INVHOUSE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 5,
    orientation: 180.0,
    distortion: -0.64,
    ..PolygonDesc::EMPTY
};
static P_DOUBLEOCTAGON: PolygonDesc = PolygonDesc {
    peripheries: 2,
    sides: 8,
    ..PolygonDesc::EMPTY
};
static P_TRIPLEOCTAGON: PolygonDesc = PolygonDesc {
    peripheries: 3,
    sides: 8,
    ..PolygonDesc::EMPTY
};
static P_MDIAMOND: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    orientation: 45.0,
    option: PolygonStyle {
        diagonals: true,
        auxlabels: true,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_MSQUARE: PolygonDesc = PolygonDesc {
    regular: true,
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        diagonals: true,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_MCIRCLE: PolygonDesc = PolygonDesc {
    regular: true,
    peripheries: 1,
    sides: 1,
    option: PolygonStyle {
        diagonals: true,
        auxlabels: true,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_STAR: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 10,
    generator: VertexGenerator::Star,
    ..PolygonDesc::EMPTY
};
static P_PROMOTER: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::PROMOTER,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_CDS: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::CDS,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_TERMINATOR: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::TERMINATOR,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_UTR: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::UTR,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_INSULATOR: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::INSULATOR,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_RIBOSITE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::RIBOSITE,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_RNASTAB: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::RNASTAB,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_PROTEASESITE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::PROTEASESITE,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_PROTEINSTAB: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::PROTEINSTAB,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_PRIMERSITE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::PRIMERSITE,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_RESTRICTIONSITE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::RESTRICTIONSITE,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_FIVEPOVERHANG: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::FIVEPOVERHANG,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_THREEPOVERHANG: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::THREEPOVERHANG,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_NOVERHANG: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::NOVERHANG,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_ASSEMBLY: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::ASSEMBLY,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_SIGNATURE: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::SIGNATURE,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_RPROMOTER: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::RPROMOTER,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_RARROW: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::RARROW,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_LARROW: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::LARROW,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};
static P_LPROMOTER: PolygonDesc = PolygonDesc {
    peripheries: 1,
    sides: 4,
    option: PolygonStyle {
        shape: special::LPROMOTER,
        ..NO_STYLE
    },
    ..PolygonDesc::EMPTY
};

/// "shape_desc" of the table.
struct ShapeRow {
    name: &'static str,
    fns: ShapeFns,
    polygon: Option<&'static PolygonDesc>,
}

/// The first one stands in for shapes that nobody knows.
static SHAPES: [ShapeRow; 62] = [
    ShapeRow {
        name: "box",
        fns: ShapeFns::Poly,
        polygon: Some(&P_BOX),
    },
    ShapeRow {
        name: "polygon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_POLYGON),
    },
    ShapeRow {
        name: "ellipse",
        fns: ShapeFns::Poly,
        polygon: Some(&P_ELLIPSE),
    },
    ShapeRow {
        name: "oval",
        fns: ShapeFns::Poly,
        polygon: Some(&P_ELLIPSE),
    },
    ShapeRow {
        name: "circle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_CIRCLE),
    },
    ShapeRow {
        name: "point",
        fns: ShapeFns::Point,
        polygon: Some(&P_CIRCLE),
    },
    ShapeRow {
        name: "egg",
        fns: ShapeFns::Poly,
        polygon: Some(&P_EGG),
    },
    ShapeRow {
        name: "triangle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_TRIANGLE),
    },
    ShapeRow {
        name: "none",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PLAINTEXT),
    },
    ShapeRow {
        name: "plaintext",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PLAINTEXT),
    },
    ShapeRow {
        name: "plain",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PLAIN),
    },
    ShapeRow {
        name: "diamond",
        fns: ShapeFns::Poly,
        polygon: Some(&P_DIAMOND),
    },
    ShapeRow {
        name: "trapezium",
        fns: ShapeFns::Poly,
        polygon: Some(&P_TRAPEZIUM),
    },
    ShapeRow {
        name: "parallelogram",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PARALLELOGRAM),
    },
    ShapeRow {
        name: "house",
        fns: ShapeFns::Poly,
        polygon: Some(&P_HOUSE),
    },
    ShapeRow {
        name: "pentagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PENTAGON),
    },
    ShapeRow {
        name: "hexagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_HEXAGON),
    },
    ShapeRow {
        name: "septagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_SEPTAGON),
    },
    ShapeRow {
        name: "octagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_OCTAGON),
    },
    ShapeRow {
        name: "note",
        fns: ShapeFns::Poly,
        polygon: Some(&P_NOTE),
    },
    ShapeRow {
        name: "tab",
        fns: ShapeFns::Poly,
        polygon: Some(&P_TAB),
    },
    ShapeRow {
        name: "folder",
        fns: ShapeFns::Poly,
        polygon: Some(&P_FOLDER),
    },
    ShapeRow {
        name: "box3d",
        fns: ShapeFns::Poly,
        polygon: Some(&P_BOX3D),
    },
    ShapeRow {
        name: "component",
        fns: ShapeFns::Poly,
        polygon: Some(&P_COMPONENT),
    },
    ShapeRow {
        name: "cylinder",
        fns: ShapeFns::Cylinder,
        polygon: Some(&P_CYLINDER),
    },
    ShapeRow {
        name: "rect",
        fns: ShapeFns::Poly,
        polygon: Some(&P_BOX),
    },
    ShapeRow {
        name: "rectangle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_BOX),
    },
    ShapeRow {
        name: "square",
        fns: ShapeFns::Poly,
        polygon: Some(&P_SQUARE),
    },
    ShapeRow {
        name: "doublecircle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_DOUBLECIRCLE),
    },
    ShapeRow {
        name: "doubleoctagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_DOUBLEOCTAGON),
    },
    ShapeRow {
        name: "tripleoctagon",
        fns: ShapeFns::Poly,
        polygon: Some(&P_TRIPLEOCTAGON),
    },
    ShapeRow {
        name: "invtriangle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_INVTRIANGLE),
    },
    ShapeRow {
        name: "invtrapezium",
        fns: ShapeFns::Poly,
        polygon: Some(&P_INVTRAPEZIUM),
    },
    ShapeRow {
        name: "invhouse",
        fns: ShapeFns::Poly,
        polygon: Some(&P_INVHOUSE),
    },
    ShapeRow {
        name: "underline",
        fns: ShapeFns::Poly,
        polygon: Some(&P_UNDERLINE),
    },
    ShapeRow {
        name: "Mdiamond",
        fns: ShapeFns::Poly,
        polygon: Some(&P_MDIAMOND),
    },
    ShapeRow {
        name: "Msquare",
        fns: ShapeFns::Poly,
        polygon: Some(&P_MSQUARE),
    },
    ShapeRow {
        name: "Mcircle",
        fns: ShapeFns::Poly,
        polygon: Some(&P_MCIRCLE),
    },
    ShapeRow {
        name: "promoter",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PROMOTER),
    },
    ShapeRow {
        name: "cds",
        fns: ShapeFns::Poly,
        polygon: Some(&P_CDS),
    },
    ShapeRow {
        name: "terminator",
        fns: ShapeFns::Poly,
        polygon: Some(&P_TERMINATOR),
    },
    ShapeRow {
        name: "utr",
        fns: ShapeFns::Poly,
        polygon: Some(&P_UTR),
    },
    ShapeRow {
        name: "insulator",
        fns: ShapeFns::Poly,
        polygon: Some(&P_INSULATOR),
    },
    ShapeRow {
        name: "ribosite",
        fns: ShapeFns::Poly,
        polygon: Some(&P_RIBOSITE),
    },
    ShapeRow {
        name: "rnastab",
        fns: ShapeFns::Poly,
        polygon: Some(&P_RNASTAB),
    },
    ShapeRow {
        name: "proteasesite",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PROTEASESITE),
    },
    ShapeRow {
        name: "proteinstab",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PROTEINSTAB),
    },
    ShapeRow {
        name: "primersite",
        fns: ShapeFns::Poly,
        polygon: Some(&P_PRIMERSITE),
    },
    ShapeRow {
        name: "restrictionsite",
        fns: ShapeFns::Poly,
        polygon: Some(&P_RESTRICTIONSITE),
    },
    ShapeRow {
        name: "fivepoverhang",
        fns: ShapeFns::Poly,
        polygon: Some(&P_FIVEPOVERHANG),
    },
    ShapeRow {
        name: "threepoverhang",
        fns: ShapeFns::Poly,
        polygon: Some(&P_THREEPOVERHANG),
    },
    ShapeRow {
        name: "noverhang",
        fns: ShapeFns::Poly,
        polygon: Some(&P_NOVERHANG),
    },
    ShapeRow {
        name: "assembly",
        fns: ShapeFns::Poly,
        polygon: Some(&P_ASSEMBLY),
    },
    ShapeRow {
        name: "signature",
        fns: ShapeFns::Poly,
        polygon: Some(&P_SIGNATURE),
    },
    ShapeRow {
        name: "rpromoter",
        fns: ShapeFns::Poly,
        polygon: Some(&P_RPROMOTER),
    },
    ShapeRow {
        name: "larrow",
        fns: ShapeFns::Poly,
        polygon: Some(&P_LARROW),
    },
    ShapeRow {
        name: "rarrow",
        fns: ShapeFns::Poly,
        polygon: Some(&P_RARROW),
    },
    ShapeRow {
        name: "lpromoter",
        fns: ShapeFns::Poly,
        polygon: Some(&P_LPROMOTER),
    },
    ShapeRow {
        name: "record",
        fns: ShapeFns::Record,
        polygon: None,
    },
    ShapeRow {
        name: "Mrecord",
        fns: ShapeFns::Record,
        polygon: None,
    },
    ShapeRow {
        name: "epsf",
        fns: ShapeFns::Epsf,
        polygon: None,
    },
    ShapeRow {
        name: "star",
        fns: ShapeFns::Star,
        polygon: Some(&P_STAR),
    },
];

fn find_row(name: &str) -> Option<&'static ShapeRow> {
    SHAPES.iter().find(|row| row.name == name)
}

/// The polygon of a shape, that of the first shape for one that is not in the table.
fn find_polygon(shape: &ShapeDesc) -> Option<&'static PolygonDesc> {
    find_row(&shape.name).unwrap_or(&SHAPES[0]).polygon
}

/// "IS_BOX"
fn is_box(shape: &ShapeDesc) -> bool {
    find_polygon(shape).is_some_and(|p| std::ptr::eq(p, &P_BOX))
}

/// "bind_shape" and "user_shape"
fn bind_shape(name: &str, np: &dyn Attrs) -> ShapeDesc {
    let has_shapefile = agget(np, "shapefile").is_some_and(|file| !file.is_empty());
    let name = if has_shapefile && name != "epsf" {
        "custom"
    } else {
        name
    };
    let row = find_row(name).unwrap_or(&SHAPES[0]);
    ShapeDesc {
        name: AgStr::text(name),
        fns: row.fns,
        polygon: row.polygon.map(PolygonDesc::to_model),
        usershape: name == "custom",
    }
}

/// "field_t" while a record is built, with its labels in it.
#[derive(Debug, Default)]
struct RecordField {
    size: Pointf,
    b: Boxf,
    fields: Vec<RecordField>,
    /// The label of a field without fields of its own.
    lp: Option<TextLabel>,
    /// Name of the port.
    id: Option<Vec<u8>>,
    /// Whether the fields are side by side.
    lr: bool,
    /// The sides of the record that the field touches.
    sides: u8,
}

impl RecordField {
    fn into_model(self, gv: &mut Gv) -> GvResult<Field> {
        Ok(Field {
            size: self.size,
            b: self.b,
            lp: self.lp.map(|lp| gv.new_label(lp)).transpose()?,
            fld: self
                .fields
                .into_iter()
                .map(|field| field.into_model(gv))
                .collect::<GvResult<_>>()?,
            id: self.id.map(|id| lossy(&id)),
            lr: self.lr,
            sides: self.sides,
        })
    }
}

#[derive(Debug)]
enum BuiltInfo {
    None,
    Polygon(Polygon),
    Record(RecordField),
}

/// What a node knows about its shape before the layout. Sizes are inches, without "rankdir".
#[derive(Debug)]
struct NodeShape {
    shape: ShapeDesc,
    width: f64,
    height: f64,
    /// Size with the pen's width.
    outline_width: f64,
    outline_height: f64,
    penwidth: f64,
    label: TextLabel,
    /// Whether the label was written as "<...>".
    html: bool,
    xlabel: Option<TextLabel>,
    info: BuiltInfo,
    has_images: bool,
}

/// The attribute with the image of a node.
fn image_attribute(shape: &ShapeDesc) -> &'static str {
    if shape.usershape {
        "shapefile"
    } else {
        "image"
    }
}

/// What nodes need to know about their graph.
#[derive(Clone, Copy)]
struct NodeEnv<'a> {
    label: LabelEnv<'a>,
    /// Name of the root graph.
    graph_name: &'a [u8],
    /// The graph attribute "quantum", or 0.
    quantum: f64,
    /// Whether the graph's own "rankdir" is LR or RL.
    realflip: bool,
}

/// What the labels of the graph `root` need.
pub(crate) fn charset_of(root: &GraphInfo) -> Charset {
    match root.charset {
        CHAR_LATIN1 => Charset::Latin1,
        CHAR_BIG5 => Charset::Big5,
        _ => Charset::Utf8,
    }
}

fn label_env<'a>(gv: &'a Gv, root: GraphId, messages: &'a RefCell<Vec<String>>) -> LabelEnv<'a> {
    let info = &gv[root];
    LabelEnv {
        measurer: gv.measurer.as_ref(),
        images: gv.images.as_ref(),
        charset: charset_of(info),
        dpi: info.drawing.as_ref().map_or(0.0, |drawing| drawing.dpi),
        messages: Some(messages),
        budget: Some(&gv.budget),
    }
}

/// The attributes of an object of the graph.
struct GvAttrs<'a> {
    gv: &'a Gv,
    obj: Obj,
}

impl Attrs for GvAttrs<'_> {
    fn attr(&self, name: &str) -> Option<AttrValue<'_>> {
        let kind = match self.obj {
            Obj::Graph(_) => AttrKind::Graph,
            Obj::Node(_) => AttrKind::Node,
            Obj::Edge(_) => AttrKind::Edge,
        };
        let value = match self.gv.syms.find(kind, name) {
            Some(sym) => self.gv.agxget(self.obj, sym?),
            None => self.gv.agget(self.obj, name),
        };
        value.map(|value| AttrValue {
            text: value.as_str().as_bytes(),
            html: value.is_html(),
        })
    }
}

/// The attributes of a node, edge or graph.
pub(crate) fn attrs_of(gv: &Gv, obj: impl Into<Obj>) -> impl Attrs + '_ {
    GvAttrs {
        gv,
        obj: obj.into(),
    }
}

/// A node and where the layout has it, for the functions of the shapes. Make a new one after changes to the node.
#[derive(Clone, Copy)]
pub(crate) struct NodeView<'a> {
    gv: &'a Gv,
    shape: &'a ShapeDesc,
    info: &'a ShapeInfo,
    label: Option<&'a TextLabel>,
    width: f64,
    height: f64,
    outline_width: f64,
    outline_height: f64,
    penwidth: f64,
    lw: f64,
    rw: f64,
    ht: f64,
    coord: Pointf,
    /// "GD_rankdir" of the graph as it is now.
    rankdir: i32,
}

/// "inside_t": what the tests of many points against one node remember. Use a new one for each node.
#[derive(Clone, Debug, Default)]
pub(crate) struct InsideContext {
    /// Test against this box of a port in place of the shape.
    pub(crate) bp: Option<Boxf>,
    scale: Option<poly::InsideScale>,
    last: usize,
}

impl<'a> NodeView<'a> {
    /// None for a node without a shape, such as a virtual one.
    pub(crate) fn new(gv: &'a Gv, n: NodeId) -> Option<Self> {
        let info = &gv[n];
        Some(Self {
            gv,
            shape: info.shape.as_deref()?,
            info: &info.shape_info,
            label: info.label.map(|label| &gv[label]),
            width: info.width,
            height: info.height,
            outline_width: info.outline_width,
            outline_height: info.outline_height,
            penwidth: late_double(&attrs_of(gv, n), "penwidth", 1.0, 0.0),
            lw: info.lw,
            rw: info.rw,
            ht: info.ht,
            coord: info.coord,
            rankdir: gv[gv.node_root(n)].rankdir(),
        })
    }

    /// "insidefn": whether the point, relative to the centre of the node, is within the shape.
    pub(crate) fn inside(&self, ctxt: &mut InsideContext, p: Pointf) -> bool {
        match (self.info, self.shape.fns) {
            (ShapeInfo::Record(info), _) => record::record_inside(self, info, ctxt, p),
            (ShapeInfo::Polygon(poly), ShapeFns::Point) => poly::point_inside(self, poly, p),
            (ShapeInfo::Polygon(poly), ShapeFns::Star) => poly::star_inside(self, poly, ctxt, p),
            (ShapeInfo::Polygon(poly), _) => poly::poly_inside(self, poly, ctxt, p),
            (ShapeInfo::None, _) => self.epsf_inside(p),
        }
    }

    fn epsf_inside(&self, p: Pointf) -> bool {
        let p = ccwrotatepf(p, 90 * self.rankdir);
        let x2 = self.ht / 2.0;
        p.y >= -x2 && p.y <= x2 && p.x >= -self.lw && p.x <= self.rw
    }

    /// "pathfn": the box between the port and the border of the node, and the side it leads to, 0 for no box. None for
    /// shapes without this function.
    pub(crate) fn path(&self, prt: &Port, side: i32) -> Option<(i32, Option<Boxf>)> {
        match (self.info, self.shape.fns) {
            (_, ShapeFns::Point | ShapeFns::Epsf) => None,
            (ShapeInfo::Record(info), _) => Some(record::record_path(self, info, prt, side)),
            _ => Some((0, None)),
        }
    }

    /// "codefn": draws the node.
    pub(crate) fn gencode(&self, job: &mut Drawing, attrs: &dyn Attrs) {
        match (self.info, self.shape.fns) {
            (ShapeInfo::Record(info), _) => record::record_gencode(job, self, info, attrs),
            (ShapeInfo::Polygon(poly), ShapeFns::Point) => {
                poly::point_gencode(job, self, poly, attrs);
            }
            (ShapeInfo::Polygon(poly), _) => poly::poly_gencode(job, self, poly, attrs),
            (ShapeInfo::None, _) => {}
        }
    }
}

/// "addLabelBB"
fn add_label_bb(bb: Boxf, lp: &TextLabel, flipxy: bool) -> Boxf {
    let p = lp.pos;
    let (width, height) = if flipxy {
        (lp.dimen.y, lp.dimen.x)
    } else {
        (lp.dimen.x, lp.dimen.y)
    };
    Boxf {
        ll: pointf(
            min_macro(p.x - width / 2., bb.ll.x),
            min_macro(p.y - height / 2., bb.ll.y),
        ),
        ur: pointf(
            max_macro(p.x + width / 2., bb.ur.x),
            max_macro(p.y + height / 2., bb.ur.y),
        ),
    }
}

/// "updateBB": extends the box of the graph by a label with a position.
pub(crate) fn update_bb(gv: &mut Gv, g: GraphId, lp: LabelId) {
    gv[g].bb = add_label_bb(gv[g].bb, &gv[lp], gv[g].flip());
}

/// "gv_nodesize": sets the sizes in points as the layout uses them.
pub fn gv_nodesize(gv: &mut Gv, n: NodeId, flip: bool) {
    let info = &mut gv[n];
    let (width, height) = if flip {
        (info.height, info.width)
    } else {
        (info.width, info.height)
    };
    let w = inch2ps(width);
    info.lw = w / 2.0;
    info.rw = w / 2.0;
    info.ht = inch2ps(height);
}

fn get_pen_color(obj: &dyn Attrs) -> Option<String> {
    ["pencolor", "color"]
        .into_iter()
        .filter_map(|name| agget(obj, name))
        .find(|color| !color.is_empty())
        .map(lossy)
}

fn read_font(obj: &dyn Attrs) -> FontInfo {
    FontInfo {
        fontsize: late_double(obj, "fontsize", DEFAULT_FONTSIZE, MIN_FONTSIZE),
        fontname: late_nnstring(obj, "fontname", DEFAULT_FONTNAME),
        fontcolor: late_nnstring(obj, "fontcolor", DEFAULT_COLOR),
        pencolor: get_pen_color(obj),
    }
}

fn label_kind(value: AttrValue) -> LabelKind {
    if value.html {
        LabelKind::Html
    } else {
        LabelKind::Plain
    }
}

/// The value of a label attribute, unless it is empty.
fn find_label<'a>(obj: &'a dyn Attrs, name: &str) -> Option<AttrValue<'a>> {
    obj.attr(name)
        .filter(|value| value.text.first().is_some_and(|&c| c != 0))
}

/// `last_label`: the text that "\L" stands for in the label itself. A node of several components gets its label more than once.
fn make_node_shape(
    env: &NodeEnv,
    name: &[u8],
    attrs: &dyn Attrs,
    last_label: Option<&[u8]>,
) -> NodeShape {
    let shape = bind_shape(&late_nnstring(attrs, "shape", "ellipse"), attrs);
    if find_row(shape.name.as_str()).is_none() && !shape.usershape {
        env.label.report(format!(
            "using {} for unknown shape {}",
            SHAPES[0].name,
            shape.name.as_str()
        ));
    }
    let obj = |label| LabelObject::Node {
        graph: env.graph_name,
        name,
        label,
    };
    let value = attrs.attr("label").unwrap_or(AttrValue {
        text: b"\\N",
        html: false,
    });
    let font = read_font(attrs);
    let kind = if shape.fns == ShapeFns::Record {
        LabelKind::Record
    } else {
        label_kind(value)
    };
    let mut label = make_label(&env.label, &obj(last_label), value.text, kind, &font);
    if kind == LabelKind::Record {
        label.html = value.html && !value.text.is_empty();
    }
    let own_label = if kind == LabelKind::Record {
        encode(&env.label, value.text)
    } else {
        label.text.as_bytes().into()
    };
    let xlabel = find_label(attrs, "xlabel").map(|value| {
        let obj = obj(Some(&own_label));
        make_label(&env.label, &obj, value.text, label_kind(value), &font)
    });
    let mut node = NodeShape {
        width: late_double(attrs, "width", 0.75, 0.01),
        height: late_double(attrs, "height", 0.5, 0.02),
        outline_width: 0.0,
        outline_height: 0.0,
        penwidth: late_double(attrs, "penwidth", 1.0, 0.0),
        label,
        html: value.html && !value.text.is_empty(),
        xlabel,
        info: BuiltInfo::None,
        has_images: false,
        shape,
    };
    match (node.shape.fns, find_polygon(&node.shape)) {
        (ShapeFns::Point, Some(desc)) => poly::point_init(attrs, &mut node, desc),
        (ShapeFns::Poly | ShapeFns::Star | ShapeFns::Cylinder, Some(desc)) => {
            poly::poly_init(env, attrs, &mut node, desc);
            if let BuiltInfo::Polygon(polygon) = &node.info {
                env.label
                    .spend(polygon.vertices.len() * size_of::<Pointf>());
            }
        }
        (ShapeFns::Record, _) => record::record_init(env, attrs, &mut node, name),
        _ => epsf_init(env, attrs, &mut node),
    }
    node
}

/// Takes the size of the file, whose drawing is left to the renderer.
fn epsf_init(env: &NodeEnv, attrs: &dyn Attrs, node: &mut NodeShape) {
    let name = agget(attrs, "shapefile").map(lossy).unwrap_or_default();
    if name.is_empty() {
        return;
    }
    if let Some(image) = env.label.images.image_info(&name) {
        node.width = ps2inch(image.w);
        node.height = ps2inch(image.h);
        node.has_images = true;
    }
}

fn label_text(gv: &Gv, label: Option<LabelId>) -> Option<&[u8]> {
    label.map(|l| gv[l].text.as_bytes())
}

/// Reads shape, size and labels of a node, "common_init_node".
pub fn common_init_node(gv: &mut Gv, n: NodeId) -> GvResult<()> {
    let root = gv.node_root(n);
    let messages = RefCell::default();
    let env = NodeEnv {
        label: label_env(gv, root, &messages),
        graph_name: gv.agnameof_graph(root).as_str().as_bytes(),
        quantum: gv[root]
            .drawing
            .as_ref()
            .map_or(0.0, |drawing| drawing.quantum),
        realflip: gv[root].realflip(),
    };
    let attrs = attrs_of(gv, n);
    let node = make_node_shape(
        &env,
        gv.agnameof(n).as_str().as_bytes(),
        &attrs,
        label_text(gv, gv[n].label),
    );
    let showboxes = late_int(&attrs, "showboxes", 0, 0).clamp(0, 255) as u8;
    drop(attrs);

    messages
        .into_inner()
        .into_iter()
        .for_each(|message| gv.warn(message));
    let shape_info = match node.info {
        BuiltInfo::None => ShapeInfo::None,
        BuiltInfo::Polygon(polygon) => ShapeInfo::Polygon(Box::new(polygon)),
        BuiltInfo::Record(field) => ShapeInfo::Record(Box::new(field.into_model(gv)?)),
    };
    let label = gv.new_label(node.label)?;
    let xlabel = node.xlabel.map(|label| gv.new_label(label)).transpose()?;
    if xlabel.is_some() {
        gv[root].has_labels |= NODE_XLABEL;
    }
    gv[root].has_images |= node.has_images;
    let info = &mut gv[n];
    info.width = node.width;
    info.height = node.height;
    info.outline_width = node.outline_width;
    info.outline_height = node.outline_height;
    info.shape = Some(Arc::new(node.shape));
    info.shape_info = shape_info;
    info.label = Some(label);
    info.xlabel = xlabel;
    info.showboxes = showboxes;
    Ok(())
}

/// The labels of an edge in the order that the original makes them.
struct EdgeLabels {
    label: Option<TextLabel>,
    xlabel: Option<TextLabel>,
    head_label: Option<TextLabel>,
    tail_label: Option<TextLabel>,
}

fn make_edge_labels(env: &LabelEnv, obj: LabelObject, attrs: &dyn Attrs) -> EdgeLabels {
    let fi = read_font(attrs);
    let lfi = FontInfo {
        fontsize: late_double(attrs, "labelfontsize", fi.fontsize, MIN_FONTSIZE),
        fontname: late_nnstring(attrs, "labelfontname", &fi.fontname),
        fontcolor: late_nnstring(attrs, "labelfontcolor", &fi.fontcolor),
        pencolor: fi.pencolor.clone(),
    };
    let make = |name: &str, own_label: Option<&TextLabel>, font: &FontInfo| {
        let value = find_label(attrs, name)?;
        let mut obj = obj;
        if let (LabelObject::Edge { label, .. }, Some(own_label)) = (&mut obj, own_label) {
            *label = Some(own_label.text.as_bytes());
        }
        Some(make_label(env, &obj, value.text, label_kind(value), font))
    };
    let label = make("label", None, &fi);
    EdgeLabels {
        xlabel: make("xlabel", label.as_ref(), &fi),
        head_label: make("headlabel", label.as_ref(), &lfi),
        tail_label: make("taillabel", label.as_ref(), &lfi),
        label,
    }
}

/// The port of one end of an edge, and whether it was given.
fn init_port(gv: &Gv, n: NodeId, attrs: &dyn Attrs, name: &str, clip: &str) -> (Port, bool) {
    let s = agget(attrs, name).unwrap_or_default();
    let mut port = chk_port(gv, n, s);
    // an empty value means true here
    if agget(attrs, clip).is_some_and(|clip| !clip.is_empty() && !mapbool(clip)) {
        port.clip = false;
    }
    (port, !s.is_empty())
}

/// Reads labels and ports of an edge, "common_init_edge". The nodes must have the sizes for the layout.
pub fn common_init_edge(gv: &mut Gv, e: EdgeId) -> GvResult<()> {
    let root = gv.edge_root(e);
    let (tail, head) = (gv.agtail(e), gv.aghead(e));
    let messages = RefCell::default();
    let env = label_env(gv, root, &messages);
    let obj = LabelObject::Edge {
        graph: gv.agnameof_graph(root).as_str().as_bytes(),
        tail: gv.agnameof(tail).as_str().as_bytes(),
        head: gv.agnameof(head).as_str().as_bytes(),
        // These are there when the edge is in several components, and so here again.
        tail_port: gv[e].tail_port.name.as_deref().map(str::as_bytes),
        head_port: gv[e].head_port.name.as_deref().map(str::as_bytes),
        directed: gv.agisdirected(root),
        label: label_text(gv, gv[e].label),
    };
    let attrs = attrs_of(gv, e);
    let labels = make_edge_labels(&env, obj, &attrs);
    let label_ontop = labels.label.is_some() && late_mapbool(&attrs, "labelfloat");
    let (tail_port, has_tail_port) = init_port(gv, tail, &attrs, "tailport", "tailclip");
    let (head_port, has_head_port) = init_port(gv, head, &attrs, "headport", "headclip");
    for name in ["arrowtail", "arrowhead"]
        .into_iter()
        .filter_map(|name| agget(&attrs, name))
    {
        if let Some(unknown) = find_unknown_arrow(name) {
            env.report(format!(
                "Arrow type \"{}\" unknown - ignoring",
                lossy(unknown)
            ));
        }
    }
    drop(attrs);

    messages
        .into_inner()
        .into_iter()
        .for_each(|message| gv.warn(message));
    let mut add_label = |label: Option<TextLabel>, bit: u8| -> GvResult<Option<LabelId>> {
        let Some(label) = label else {
            return Ok(None);
        };
        gv[root].has_labels |= bit;
        gv.new_label(label).map(Some)
    };
    let label = add_label(labels.label, EDGE_LABEL)?;
    let xlabel = add_label(labels.xlabel, EDGE_XLABEL)?;
    let head_label = add_label(labels.head_label, HEAD_LABEL)?;
    let tail_label = add_label(labels.tail_label, TAIL_LABEL)?;
    gv[tail].has_port |= has_tail_port;
    gv[head].has_port |= has_head_port;
    let info = &mut gv[e];
    info.label = label;
    info.label_ontop = label_ontop;
    info.xlabel = xlabel;
    info.head_label = head_label;
    info.tail_label = tail_label;
    info.tail_port = tail_port;
    info.head_port = head_port;
    Ok(())
}

/// "do_graph_label" of common/input.c: the label of a graph or cluster, its place, and the border of a cluster.
pub fn do_graph_label(gv: &mut Gv, sg: GraphId) -> GvResult<()> {
    let root = gv.agroot(sg);
    let messages = RefCell::default();
    let attrs = attrs_of(gv, sg);
    let Some(value) = find_label(&attrs, "label") else {
        return Ok(());
    };
    let obj = LabelObject::Graph {
        name: gv.agnameof_graph(sg).as_str().as_bytes(),
        label: None,
    };
    let env = label_env(gv, root, &messages);
    let label = make_label(
        &env,
        &obj,
        value.text,
        label_kind(value),
        &read_font(&attrs),
    );
    let first = |name: &str| agget(&attrs, name).and_then(|value| value.first().copied());
    let mut pos = match (sg == root, first("labelloc")) {
        (true, Some(b't')) => LABEL_AT_TOP,
        (true, _) | (false, Some(b'b')) => LABEL_AT_BOTTOM,
        (false, _) => LABEL_AT_TOP,
    };
    pos |= match first("labeljust") {
        Some(b'l') => LABEL_AT_LEFT,
        Some(b'r') => LABEL_AT_RIGHT,
        _ => 0,
    };
    drop(attrs);

    messages
        .into_inner()
        .into_iter()
        .for_each(|message| gv.warn(message));
    let dimen = pad(label.dimen);
    let label = gv.new_label(label)?;
    let is_flipped = gv[root].flip();
    gv[root].has_labels |= GRAPH_LABEL;
    let info = &mut gv[sg];
    info.label = Some(label);
    info.label_pos = pos;
    if sg == root {
        return Ok(());
    }
    let is_top = pos & LABEL_AT_TOP != 0;
    if is_flipped {
        // rotated later, back to the top or bottom
        info.border[if is_top { RIGHT_IX } else { LEFT_IX }] = pointf(dimen.y, dimen.x);
    } else {
        info.border[if is_top { TOP_IX } else { BOTTOM_IX }] = dimen;
    }
    Ok(())
}

/// The value of the attribute "splines" as a flag, "edgeType"; None for one that nobody knows.
fn edge_type(s: &str) -> Option<u16> {
    match s.as_bytes().first() {
        Some(b'0') => return Some(EDGETYPE_LINE),
        Some(b'1'..=b'9') => return Some(EDGETYPE_SPLINE),
        _ => {}
    }
    match s.to_ascii_lowercase().as_str() {
        "curved" => Some(EDGETYPE_CURVED),
        "compound" => Some(EDGETYPE_COMPOUND),
        "false" | "line" | "no" => Some(EDGETYPE_LINE),
        "none" => Some(EDGETYPE_NONE),
        "ortho" => Some(EDGETYPE_ORTHO),
        "polyline" => Some(EDGETYPE_PLINE),
        "spline" | "true" | "yes" => Some(EDGETYPE_SPLINE),
        _ => None,
    }
}

/// "setEdgeType"
pub fn set_edge_type(gv: &mut Gv, g: GraphId, default_value: u16) {
    let splines = gv.agget(g, "splines").map(|s| s.as_str().to_owned());
    let et = match splines.as_deref() {
        None => default_value,
        Some("") => EDGETYPE_NONE,
        Some(s) => edge_type(s).unwrap_or_else(|| {
            gv.warn(format!("Unknown \"splines\" value: \"{s}\" - ignored"));
            default_value
        }),
    };
    gv[g].flags |= et;
}

#[cfg(test)]
mod tests;
