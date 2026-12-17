//! The Qt .model format stores shape parameters in a different order per type.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt::Write;

pub const MAX_OBJECTS: usize = 2048;
pub const LIMIT: f32 = 1_000_000.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Object {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub color: [f32; 3],
    pub position: Vec3,
    pub channels: [Option<String>; 3],
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Shape {
    Axes {
        min: Vec3,
        max: Vec3,
    },
    Sphere {
        radius: f32,
    },
    Cube {
        size: Vec3,
    },
    Bracket {
        size: Vec3,
    },
    Plane {
        size: Vec2,
        angles: Vec3,
    },
    Line {
        height: f32,
        width: f32,
        target: Option<u32>,
    },
    Spiral {
        height: f32,
        radius: f32,
        target: Option<u32>,
    },
}

impl Shape {
    pub fn palette() -> [Shape; 6] {
        [
            Self::Sphere { radius: 0.5 },
            Self::Cube { size: Vec3::ONE },
            Self::Plane {
                size: Vec2::splat(8.0),
                angles: Vec3::ZERO,
            },
            Self::Bracket {
                size: Vec3::new(4.0, 1.0, 1.0),
            },
            Self::Line {
                height: 2.0,
                width: 2.0,
                target: None,
            },
            Self::Spiral {
                height: 2.0,
                radius: 0.2,
                target: None,
            },
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Axes { .. } => "Axes",
            Self::Sphere { .. } => "Sphere",
            Self::Cube { .. } => "Cube",
            Self::Bracket { .. } => "Bracket",
            Self::Plane { .. } => "Plane",
            Self::Line { .. } => "Line",
            Self::Spiral { .. } => "Spiral",
        }
    }

    pub fn target(&self) -> Option<u32> {
        match self {
            Self::Spiral { target, .. } | Self::Line { target, .. } => *target,
            _ => None,
        }
    }

    fn valid(&self) -> bool {
        let dim = |v: f32| v > 0.0 && v <= LIMIT;
        match *self {
            Self::Axes { min, max } => {
                valid_position(min) && valid_position(max) && min.cmplt(max).all()
            }
            Self::Sphere { radius } => dim(radius),
            Self::Cube { size } | Self::Bracket { size } => size.to_array().into_iter().all(dim),
            Self::Plane { size, angles } => dim(size.x) && dim(size.y) && valid_position(angles),
            Self::Line { height, width, .. } => dim(height) && dim(width),
            Self::Spiral { height, radius, .. } => dim(height) && dim(radius),
        }
    }
}

pub fn valid_position(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() <= LIMIT
}

impl Object {
    pub fn new(id: u32, shape: Shape) -> Self {
        Self {
            id,
            name: format!("{} {id}", shape.name()),
            visible: true,
            color: match shape {
                Shape::Axes { .. } => [0.39, 0.51, 0.62],
                Shape::Plane { .. } | Shape::Bracket { .. } => [0.42, 0.49, 0.56],
                Shape::Spiral { .. } | Shape::Line { .. } => [1.0, 0.66, 0.21],
                _ => [0.15, 0.74, 0.97],
            },
            position: Vec3::ZERO,
            channels: Default::default(),
            shape,
        }
    }

    pub fn axes() -> Self {
        let mut obj = Self::new(
            0,
            Shape::Axes {
                min: Vec3::splat(-5.0),
                max: Vec3::splat(5.0),
            },
        );
        obj.name = "Axes".into();
        obj
    }

    pub fn is_axes(&self) -> bool {
        matches!(self.shape, Shape::Axes { .. })
    }
}

pub fn validate(objects: &[Object]) -> Result<(), String> {
    if objects.is_empty() || !objects[0].is_axes() || objects.len() > MAX_OBJECTS {
        return Err(format!(
            "Expected axes first, with at most {MAX_OBJECTS} objects"
        ));
    }
    let mut ids = HashSet::new();
    let mut spheres = HashSet::new();
    for (i, o) in objects.iter().enumerate() {
        if !ids.insert(o.id) || o.id > i32::MAX as u32 {
            return Err(format!("Duplicate or out-of-range ID {}", o.id));
        }
        if o.name.trim().is_empty() || o.name.contains(['|', '\n', '\r']) {
            return Err(format!("Invalid name for object {}", o.id));
        }
        if o.is_axes()
            && (i != 0 || o.position != Vec3::ZERO || o.channels.iter().any(Option::is_some))
        {
            return Err("Axes must appear once at the origin".into());
        }
        if !o.shape.valid()
            || !valid_position(o.position)
            || o.color.iter().any(|v| !(0.0..=1.0).contains(v))
        {
            return Err(format!("Invalid geometry or color for {}", o.name));
        }
        if matches!(o.shape, Shape::Sphere { .. }) {
            spheres.insert(o.id);
        }
    }
    for o in objects {
        if let Some(id) = o.shape.target() {
            if !spheres.contains(&id) {
                return Err(format!("{} expects a sphere with ID {id}", o.name));
            }
        }
    }
    Ok(())
}

fn parse_object(line: &str) -> Result<Object, String> {
    let v: Vec<_> = line.split('|').map(str::trim).collect();
    let field = |i: usize| {
        v.get(i)
            .copied()
            .ok_or_else(|| format!("Missing field {}", i + 1))
    };
    let num = |i: usize| {
        field(i)?
            .parse::<f32>()
            .map_err(|_| format!("Invalid number in field {}", i + 1))
    };
    let xyz =
        |i: usize| -> Result<Vec3, String> { Ok(Vec3::new(num(i)?, num(i + 1)?, num(i + 2)?)) };
    let id = field(2)?.parse().map_err(|_| "Invalid object ID")?;
    let target = || -> Result<Option<u32>, String> {
        match field(11)? {
            "-1" => Ok(None),
            raw => Ok(Some(raw.parse().map_err(|_| "Invalid target ID")?)),
        }
    };
    let (shape, len) = match field(1)? {
        "AXES" => (
            Shape::Axes {
                min: Vec3::new(num(6)?, num(8)?, num(10)?),
                max: Vec3::new(num(7)?, num(9)?, num(11)?),
            },
            12,
        ),
        "SPHERE" => (Shape::Sphere { radius: num(9)? }, 10),
        "CUBE" => (Shape::Cube { size: xyz(9)? }, 12),
        "BRACKET" => (Shape::Bracket { size: xyz(9)? }, 12),
        "PLANE" => (
            Shape::Plane {
                size: Vec2::new(num(9)?, num(10)?),
                angles: xyz(11)?,
            },
            14,
        ),
        "LINE" => (
            Shape::Line {
                height: num(9)?,
                width: num(10)?,
                target: target()?,
            },
            12,
        ),
        "SPIRAL" => (
            Shape::Spiral {
                height: num(9)?,
                radius: num(10)?,
                target: target()?,
            },
            12,
        ),
        kind => return Err(format!("Unknown shape {kind}")),
    };
    if v.len() != len {
        return Err(format!("Expected {len} fields, got {}", v.len()));
    }
    let mut obj = Object::new(id, shape);
    obj.name = field(0)?.to_owned();
    obj.color = xyz(3)?.to_array();
    if !obj.is_axes() {
        obj.position = xyz(6)?;
    }
    Ok(obj)
}

pub fn parse_model(text: &str) -> Result<Vec<Object>, String> {
    let mut objects = Vec::new();
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if objects.len() >= MAX_OBJECTS {
            return Err("Too many scene objects".into());
        }
        objects.push(parse_object(line).map_err(|e| format!("Model line {}: {e}", i + 1))?);
    }
    validate(&objects)?;
    Ok(objects)
}

/// The original format cannot represent visibility, animation or camera state.
pub fn write_model(objects: &[Object]) -> Result<String, String> {
    validate(objects)?;
    let mut out = String::new();
    for o in objects {
        let [r, g, b] = o.color;
        write!(
            out,
            "{}|{}|{}|{r}|{g}|{b}",
            o.name.trim(),
            o.shape.name().to_uppercase(),
            o.id
        )
        .unwrap();
        if !o.is_axes() {
            let p = o.position;
            write!(out, "|{}|{}|{}", p.x, p.y, p.z).unwrap();
        }
        let dest = o.shape.target().map_or(-1, |id| id as i64);
        match o.shape {
            Shape::Axes { min, max } => writeln!(
                out,
                "|{}|{}|{}|{}|{}|{}",
                min.x, max.x, min.y, max.y, min.z, max.z
            ),
            Shape::Sphere { radius } => writeln!(out, "|{radius}"),
            Shape::Cube { size } | Shape::Bracket { size } => {
                writeln!(out, "|{}|{}|{}", size.x, size.y, size.z)
            }
            Shape::Plane { size, angles } => writeln!(
                out,
                "|{}|{}|{}|{}|{}",
                size.x, size.y, angles.x, angles.y, angles.z
            ),
            Shape::Line { height, width, .. } => writeln!(out, "|{height}|{width}|{dest}"),
            Shape::Spiral { height, radius, .. } => writeln!(out, "|{height}|{radius}|{dest}"),
        }
        .unwrap();
    }
    Ok(out)
}
