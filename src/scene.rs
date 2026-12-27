//! Схема сцены. Порядок в `vars` и `points` = порядок вычисления.

use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum Mode {
    #[serde(rename = "2d")]
    D2,
    #[serde(rename = "3d")]
    D3,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Param {
    pub id: String,
    pub name: Option<String>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Named {
    pub id: String,
    pub expr: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum PointAt {
    Coords(Vec<String>),
    Call(String),
}

#[derive(Serialize, Deserialize, Clone)]
pub struct PointDef {
    pub id: String,
    pub at: PointAt,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Layer {
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub on: bool,
}

/// Именованный пресет ориентации камеры (3d).
#[derive(Serialize, Deserialize, Clone)]
pub struct ViewDef {
    pub name: String,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Calc {
    pub name: String,
    pub expr: String,
    #[serde(default)]
    pub answer: bool,
    #[serde(default = "yes")]
    pub exact: bool,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub hl: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Element {
    Segment {
        pts: Vec<String>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
        width: Option<f32>,
        style: Option<String>,
    },
    Polygon {
        pts: Vec<String>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        fill: Option<String>,
        stroke: Option<String>,
        width: Option<f32>,
        #[serde(default)]
        sort3d: bool,
    },
    Faces {
        polys: Vec<Vec<String>>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
    },
    Edges {
        segs: Vec<Vec<String>>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        hidden: Option<String>,
        color: Option<String>,
    },
    Point {
        p: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label_offset: Option<[f32; 2]>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        label: Option<String>,
        color: Option<String>,
        r: Option<f32>,
    },
    CircleThrough {
        pts: Vec<String>,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
    },
    Angle {
        vertex: String,
        from: String,
        to: String,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        label: Option<String>,
        color: Option<String>,
        #[serde(default)]
        double: bool,
        r: Option<f32>,
    },
    RightAngle {
        vertex: String,
        p1: String,
        p2: String,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
        size: Option<f32>,
    },
    Dim {
        p1: String,
        p2: String,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        label: Option<String>,
        color: Option<String>,
        offset: Option<f32>,
        side: Option<f32>,
    },
    Plot {
        expr: String,
        domain: [f64; 2],
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
        width: Option<f32>,
        samples: Option<usize>,
        style: Option<String>,
    },
    Roots {
        expr: String,
        domain: [f64; 2],
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
        color: Option<String>,
        on: Option<String>,
        #[serde(default = "yes")]
        labels: bool,
        samples: Option<usize>,
    },
    ParamScan {
        param: String,
        min: f64,
        max: f64,
        steps: usize,
        target: usize,
        layer: String,
        #[serde(default)]
        hl: Vec<String>,
    },
}

macro_rules! get {
    ($s:expr, $f:ident) => {
        match $s {
            Element::Segment { $f, .. }
            | Element::Polygon { $f, .. }
            | Element::Faces { $f, .. }
            | Element::Edges { $f, .. }
            | Element::Point { $f, .. }
            | Element::CircleThrough { $f, .. }
            | Element::Angle { $f, .. }
            | Element::RightAngle { $f, .. }
            | Element::Dim { $f, .. }
            | Element::Plot { $f, .. }
            | Element::Roots { $f, .. }
            | Element::ParamScan { $f, .. } => $f,
        }
    };
}

impl Element {
    pub fn layer(&self) -> &str {
        get!(self, layer)
    }
    pub fn hl(&self) -> &[String] {
        get!(self, hl)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Scene {
    pub version: u32,
    pub mode: Mode,
    pub title: String,
    #[serde(default)]
    pub problem: Option<String>, // ← НОВОЕ: текст условия
    #[serde(default)]
    pub params: Vec<Param>,
    #[serde(default)]
    pub vars: Vec<Named>,
    pub points: Vec<PointDef>,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub views: Vec<ViewDef>,
    pub elements: Vec<Element>,
    #[serde(default)]
    pub calcs: Vec<Calc>,
    #[serde(default)]
    pub proof: Option<String>,
    /// Complete answer to the original task, including non-numeric cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_text: Option<String>,
}

/// Вариант целиком: несколько задач в одном файле.
#[derive(Serialize, Deserialize, Clone)]
pub struct Bundle {
    #[serde(default)]
    pub name: Option<String>,
    pub scenes: Vec<Scene>,
}
