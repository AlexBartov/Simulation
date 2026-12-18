use crate::scene::{self, Object, Shape, LIMIT, MAX_OBJECTS};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use simulation::{Mode, Sample};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Table {
    pub names: Vec<String>,
    columns: Vec<Vec<f64>>,
}

impl Table {
    pub fn from_csv(text: &str) -> Result<Self, String> {
        let mut reader = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(text.as_bytes());
        let names: Vec<_> = reader
            .headers()
            .map_err(|e| e.to_string())?
            .iter()
            .map(str::to_owned)
            .collect();
        let mut columns = vec![Vec::new(); names.len()];
        for (row, record) in reader.records().enumerate() {
            let record = record.map_err(|e| e.to_string())?;
            for (i, s) in record.iter().enumerate() {
                let v = s
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| {
                        format!(
                            "CSV row {}, column {}: expected a finite number",
                            row + 2,
                            names[i]
                        )
                    })?;
                columns[i].push(v);
            }
        }
        let table = Self { names, columns };
        table.validate()?;
        Ok(table)
    }

    fn validate(&self) -> Result<(), String> {
        let mut unique = HashSet::new();
        if self.names.len() != self.columns.len()
            || self.names.is_empty()
            || self.columns[0].is_empty()
        {
            return Err("Expected column headers and at least one sample".into());
        }
        for (name, values) in self.names.iter().zip(&self.columns) {
            if name.trim().is_empty() || !unique.insert(name.trim().to_ascii_lowercase()) {
                return Err(format!("Empty or duplicate column name: {name}"));
            }
            if values.len() != self.columns[0].len() || values.iter().any(|v| !v.is_finite()) {
                return Err(format!("Invalid column {name}"));
            }
        }
        Ok(())
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }

    pub fn values(&self, name: &str) -> Option<&[f64]> {
        self.columns.get(self.index(name)?).map(Vec::as_slice)
    }

    pub fn is_clock(&self, i: usize) -> bool {
        self.columns.get(i).is_some_and(|c| {
            !c.is_empty()
                && (c[c.len() - 1] - c[0]).is_finite()
                && c.windows(2).all(|p| p[1] >= p[0])
        })
    }

    fn default_clock(&self) -> Result<usize, String> {
        let idx = self
            .index("time")
            .or_else(|| self.index("t"))
            .or_else(|| (0..self.names.len()).find(|&i| self.is_clock(i)))
            .ok_or("CSV needs a nondecreasing time column")?;
        if !self.is_clock(idx) {
            return Err(format!("{} must be nondecreasing", self.names[idx]));
        }
        Ok(idx)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            yaw: 0.36,
            pitch: 0.31,
            distance: 11.0,
            fov: 44.0,
            near: 0.02,
            far: 2000.0,
        }
    }
}

impl Camera {
    pub fn eye(self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.focus + self.distance * Vec3::new(sy * cp, sp, cy * cp)
    }

    pub fn matrix(self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov.to_radians(), aspect, self.near, self.far)
            * Mat4::look_at_rh(self.eye(), self.focus, Vec3::Y)
    }

    pub fn pan(&mut self, dx: f32, dy: f32, screen_height: f32) {
        let dir = (self.focus - self.eye()).normalize_or_zero();
        let right = dir.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(dir);
        let unit =
            2.0 * self.distance * (self.fov.to_radians() * 0.5).tan() / screen_height.max(1.0);
        self.focus = (self.focus + (-right * dx + up * dy) * unit)
            .clamp(Vec3::splat(-LIMIT), Vec3::splat(LIMIT));
    }

    fn valid(self) -> bool {
        scene::valid_position(self.focus)
            && self.yaw.is_finite()
            && (-1.55..=1.55).contains(&self.pitch)
            && (0.05..=10_000_000.0).contains(&self.distance)
            && (10.0..=110.0).contains(&self.fov)
            && self.near >= 0.001
            && self.far > self.near
            && self.far <= 100_000_000.0
            && self.eye().distance_squared(self.focus) > 0.0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    version: u8,
    pub objects: Vec<Object>,
    pub table: Option<Arc<Table>>,
    pub clock: usize,
    pub camera: Camera,
    pub time: f64,
    pub speed: f64,
    pub repeat: bool,
    pub hold: bool,
    pub grid: bool,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            objects: vec![Object::axes()],
            table: None,
            clock: 0,
            camera: Camera::default(),
            time: 0.0,
            speed: 1.0,
            repeat: false,
            hold: false,
            grid: true,
        }
    }
}

impl Project {
    pub fn from_model(text: &str) -> Result<Self, String> {
        let mut p = Self {
            objects: scene::parse_model(text)?,
            ..Self::default()
        };
        p.fit();
        Ok(p)
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let project: Self =
            serde_json::from_str(text).map_err(|e| format!("Invalid project: {e}"))?;
        project.validate()?;
        Ok(project)
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("Unsupported project version {}", self.version));
        }
        scene::validate(&self.objects)?;
        if !self.camera.valid() || !(0.05..=10.0).contains(&self.speed.abs()) {
            return Err("Invalid camera or playback speed".into());
        }
        if let Some(data) = &self.table {
            data.validate()?;
            if !data.is_clock(self.clock) {
                return Err("Invalid time column".into());
            }
        } else if self.clock != 0 {
            return Err("Clock without data".into());
        }
        let (start, end) = self.range();
        if !(start..=end).contains(&self.time) {
            return Err("Time outside the recording".into());
        }
        for o in &self.objects {
            for col in o.channels.iter().flatten() {
                if self.table.as_ref().and_then(|d| d.index(col)).is_none() {
                    return Err(format!("Missing column {col} for {}", o.name));
                }
            }
        }
        Ok(())
    }

    pub fn add(&mut self, shape: Shape) -> Option<u32> {
        if self.objects.len() >= MAX_OBJECTS || matches!(shape, Shape::Axes { .. }) {
            return None;
        }
        let ids: HashSet<_> = self.objects.iter().map(|o| o.id).collect();
        let id = (1..=MAX_OBJECTS as u32).find(|i| !ids.contains(i))?;
        self.objects.push(Object::new(id, shape));
        Some(id)
    }

    pub fn remove(&mut self, id: u32) {
        self.objects.retain(|o| o.id != id || o.is_axes());
        for o in &mut self.objects {
            match &mut o.shape {
                Shape::Spiral { target, .. } | Shape::Line { target, .. }
                    if *target == Some(id) =>
                {
                    *target = None
                }
                _ => {}
            }
        }
    }

    /// Build and check the new table before touching the current bindings.
    pub fn import_csv(&mut self, text: &str) -> Result<usize, String> {
        let table = Table::from_csv(text)?;
        let clock = table.default_clock()?;
        let mut detached = 0;
        for obj in &mut self.objects {
            for name in &mut obj.channels {
                if name.as_ref().is_some_and(|n| table.index(n).is_none()) {
                    *name = None;
                    detached += 1;
                }
            }
        }
        self.time = table.columns[clock][0];
        self.clock = clock;
        self.table = Some(Arc::new(table));
        Ok(detached)
    }

    pub fn set_clock(&mut self, clock: usize) -> Result<(), String> {
        let table = self.table.as_ref().ok_or("No CSV loaded")?;
        if !table.is_clock(clock) {
            return Err("Time must be nondecreasing".into());
        }
        self.clock = clock;
        self.time = table.columns[clock][0];
        Ok(())
    }

    pub fn times(&self) -> &[f64] {
        self.table
            .as_ref()
            .and_then(|t| t.columns.get(self.clock))
            .map_or(&[], Vec::as_slice)
    }

    pub fn range(&self) -> (f64, f64) {
        let t = self.times();
        (
            t.first().copied().unwrap_or(0.0),
            t.last().copied().unwrap_or(0.0),
        )
    }

    pub fn step(&mut self, forward: bool) {
        let t = self.times();
        if !t.is_empty() {
            let i = if forward {
                t.partition_point(|&v| v <= self.time).min(t.len() - 1)
            } else {
                t.partition_point(|&v| v < self.time).saturating_sub(1)
            };
            self.time = t[i];
        }
    }

    /// Returns true while playback should continue.
    pub fn advance(&mut self, seconds: f64) -> bool {
        let (a, b) = self.range();
        if a >= b {
            return false;
        }
        let next = self.time + seconds * self.speed;
        if self.repeat && (next > b || next < a) {
            self.time = a + (next - a).rem_euclid(b - a);
            return true;
        }
        self.time = next.clamp(a, b);
        if self.speed > 0.0 {
            next < b || self.repeat
        } else {
            next > a || self.repeat
        }
    }

    pub fn sample(&self, t: f64) -> Option<Sample> {
        Sample::at(
            self.times(),
            t,
            if self.hold { Mode::Hold } else { Mode::Linear },
        )
    }

    pub fn position(&self, o: &Object, sample: Option<Sample>) -> Vec3 {
        let mut p = o.position;
        if let (Some(data), Some(s)) = (&self.table, sample) {
            for (axis, col) in o.channels.iter().enumerate() {
                if let Some(value) = col
                    .as_deref()
                    .and_then(|c| data.values(c))
                    .and_then(|v| s.read(v))
                {
                    p[axis] = (value as f32).clamp(-LIMIT, LIMIT);
                }
            }
        }
        p
    }

    pub fn positions(&self) -> HashMap<u32, Vec3> {
        let sample = self.sample(self.time);
        self.objects
            .iter()
            .map(|o| (o.id, self.position(o, sample)))
            .collect()
    }

    pub fn fit(&mut self) {
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = -low;
        for o in self.objects.iter().filter(|o| o.visible && !o.is_axes()) {
            let radius = match o.shape {
                Shape::Sphere { radius } => Vec3::splat(radius),
                Shape::Cube { size } | Shape::Bracket { size } => size * 0.5,
                Shape::Plane { size, .. } => Vec3::new(size.x * 0.5, 0.0, size.y * 0.5),
                Shape::Spiral { height, target, .. } | Shape::Line { height, target, .. } => {
                    if target.is_none() {
                        high = high.max(o.position + Vec3::Y * height);
                    }
                    Vec3::splat(0.2)
                }
                Shape::Axes { .. } => continue,
            };
            let mut a = o.position;
            let mut b = a;
            for (j, name) in o.channels.iter().enumerate() {
                if let Some(v) = name.as_deref().and_then(|n| self.table.as_ref()?.values(n)) {
                    for &x in v {
                        let value = (x as f32).clamp(-LIMIT, LIMIT);
                        a[j] = a[j].min(value);
                        b[j] = b[j].max(value);
                    }
                }
            }
            low = low.min(a - radius);
            high = high.max(b + radius);
        }
        if !low.is_finite() {
            self.camera = Camera::default();
            return;
        }
        self.camera.focus = ((low + high) * 0.5).clamp(Vec3::splat(-LIMIT), Vec3::splat(LIMIT));
        let span = (high - low).max_element().max(1.0);
        self.camera.distance =
            (span * 0.76 / (self.camera.fov.to_radians() * 0.5).tan()).clamp(0.1, 10_000_000.0);
        self.camera.near = (self.camera.distance / 2000.0).max(0.001);
        self.camera.far = (self.camera.distance * 100.0).clamp(200.0, 100_000_000.0);
    }
}

pub const BALL: &str = include_str!("../../legacy/examples/models/BouncingBall.model");
pub const SPRINGS: &str = include_str!("../../legacy/examples/models/2SpringBodies.model");
pub const BALL_CSV: &str = include_str!("../../legacy/examples/CSVs/result_ball_k=0.7.csv");
pub const ML: &str = include_str!("../../ml/output/comparison.model");
pub const ML_CSV: &str = include_str!("../../ml/output/motion.csv");
const TWO_BALLS: &str = "Axes|AXES|0|0.28|0.36|0.44|-6|6|-1|11|-4|4
e=0.60|SPHERE|1|0.12|0.78|1|-1.6|10|0|0.45
e=0.75|SPHERE|2|1|0.48|0.11|1.6|10|0|0.45
Ground|PLANE|3|0.43|0.48|0.53|0|-0.45|0|13|7|0|0|0";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Example {
    TwoBalls,
    Comparison,
    Ball,
    Springs,
}

impl Example {
    pub fn title(self) -> &'static str {
        match self {
            Self::TwoBalls => "Two bouncing balls",
            Self::Comparison => "ML comparison",
            Self::Ball => "Bouncing ball",
            Self::Springs => "Two springs",
        }
    }

    pub fn open(self) -> Result<Project, String> {
        let mut p = match self {
            Self::TwoBalls => {
                let mut p = Project::from_model(TWO_BALLS)?;
                p.table = Some(Arc::new(Table {
                    names: vec!["TIME".into(), "blue_y".into(), "orange_y".into()],
                    columns: crate::bounce::recording(),
                }));
                p.objects[1].channels[1] = Some("blue_y".into());
                p.objects[2].channels[1] = Some("orange_y".into());
                p
            }
            Self::Comparison => {
                let mut p = Project::from_model(ML)?;
                p.import_csv(ML_CSV)?;
                p.objects[1].channels[1] = Some("y_true".into());
                p.objects[2].channels[1] = Some("y_pred".into());
                p
            }
            Self::Ball => {
                let mut p = Project::from_model(BALL)?;
                p.import_csv(BALL_CSV)?;
                p.objects[1].channels[1] = Some("y".into());
                p
            }
            Self::Springs => {
                let mut p = Project::from_model(SPRINGS)?;
                // The old project shipped only the geometry for this example.
                let mut csv = String::from("TIME,left,right\n");
                for i in 0..=600 {
                    let t = i as f64 / 100.0;
                    let shift = (t * std::f64::consts::TAU / 3.0).sin() * 0.85;
                    csv.push_str(&format!("{t},{shift},{}\n", 3.5 - shift));
                }
                p.import_csv(&csv)?;
                p.objects[1].channels[0] = Some("left".into());
                p.objects[2].channels[0] = Some("right".into());
                p.repeat = true;
                p
            }
        };
        p.fit();
        p.camera.yaw = 0.29;
        p.camera.pitch = 0.22;
        if self == Self::Springs {
            p.camera.distance = 11.;
            p.camera.pitch = 0.34;
        } else if matches!(self, Self::Comparison | Self::TwoBalls) {
            // Leave room for both labels at release and the ground at impact.
            p.camera.focus.y = 4.95;
            p.camera.distance = 18.8;
            p.camera.yaw = 0.2;
            p.camera.pitch = 0.25;
        } else {
            p.camera.focus.y = 4.5;
            p.camera.distance = 18.0;
        }
        p.validate()?;
        Ok(p)
    }
}
