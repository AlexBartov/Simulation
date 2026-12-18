use simulation_editor::{
    project::{Example, Project},
    scene::Shape,
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};
use std::{path::Path, sync::Arc};

const HISTORY: usize = 64;

#[derive(Clone)]
pub struct Snapshot {
    p: Project,
    selected: Option<u32>,
}

pub struct Document {
    pub p: Project,
    pub selected: Option<u32>,
    pub playing: bool,
    pub name: String,
    #[cfg(not(target_arch = "wasm32"))]
    pub path: Option<PathBuf>,
    saved: Project,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    continuous: bool,
}

// The playhead and camera are saved as a convenience. Watching a run does
// not make a document dirty, or fill the undo stack with camera movements.
fn same_recording(a: &Project, b: &Project) -> bool {
    a.clock == b.clock
        && match (&a.table, &b.table) {
            (Some(t), Some(u)) => Arc::ptr_eq(t, u),
            (None, None) => true,
            _ => false,
        }
}

fn edited(a: &Project, b: &Project) -> bool {
    !same_recording(a, b)
        || a.objects != b.objects
        || a.grid != b.grid
        || a.hold != b.hold
        || a.speed != b.speed
        || a.repeat != b.repeat
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn label(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(not(target_arch = "wasm32"))]
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{} · {e}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
fn atomic_write(path: &Path, text: &str) -> io::Result<()> {
    // Stay on the same filesystem as the destination, even for removable drives.
    let tmp = path.with_file_name(format!(".simulation-{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

impl Document {
    pub fn new(p: Project, name: String) -> Self {
        Self {
            selected: p
                .objects
                .iter()
                .find(|o| !o.is_axes() && o.visible)
                .map(|o| o.id),
            playing: false,
            name,
            #[cfg(not(target_arch = "wasm32"))]
            path: None,
            saved: p.clone(),
            p,
            undo: Vec::new(),
            redo: Vec::new(),
            continuous: false,
        }
    }

    pub fn example(which: Example) -> Result<Self, String> {
        Ok(Self::new(which.open()?, which.title().into()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut doc = Self::decode(path, &read(path)?)?;
        if extension(path) == "sim" {
            doc.path = Some(path.to_owned());
        }
        Ok(doc)
    }

    pub fn decode(path: &Path, text: &str) -> Result<Self, String> {
        match extension(path).as_str() {
            "sim" => Ok(Self::new(Project::from_json(text)?, label(path))),
            "model" => Ok(Self::new(Project::from_model(text)?, label(path))),
            _ => Err("Open a .sim project, .model scene or .csv recording".into()),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn import(&mut self, path: &Path) -> Result<String, String> {
        self.import_text(&read(path)?)
    }

    pub fn import_text(&mut self, text: &str) -> Result<String, String> {
        let before = self.snapshot();
        let detached = self.p.import_csv(text)?;
        self.record(before, false);
        self.playing = false;
        Ok(format!(
            "{} samples imported · {detached} bindings cleared",
            self.p.times().len()
        ))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&mut self, path: &Path, model: bool) -> Result<String, String> {
        let (expected, text) = if model {
            (
                "model",
                simulation_editor::scene::write_model(&self.p.objects)?,
            )
        } else {
            ("sim", self.p.to_json()?)
        };
        if extension(path) != expected {
            return Err(format!("Choose a .{expected} filename"));
        }
        atomic_write(path, &text).map_err(|e| format!("{} · {e}", path.display()))?;
        if model {
            Ok("Exported geometry only. Use Save for data and animation.".into())
        } else {
            self.name = label(path);
            self.path = Some(path.to_owned());
            self.saved = self.p.clone();
            Ok(format!("Saved {}", path.display()))
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mark_saved(&mut self) {
        self.saved = self.p.clone();
    }

    pub fn dirty(&self) -> bool {
        edited(&self.saved, &self.p)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            p: self.p.clone(),
            selected: self.selected,
        }
    }

    pub fn record(&mut self, before: Snapshot, continuous: bool) {
        if edited(&self.p, &before.p) {
            if !self.continuous || !continuous {
                if self.undo.len() == HISTORY {
                    self.undo.remove(0);
                }
                self.undo.push(before);
            }
            self.redo.clear();
            self.continuous = continuous;
        }
        if !continuous {
            self.continuous = false;
        }
    }

    pub fn undo(&mut self, redo: bool) {
        let Some(mut past) = (if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        }) else {
            return;
        };
        let now = self.snapshot();
        if redo {
            self.undo.push(now)
        } else {
            self.redo.push(now)
        }
        if same_recording(&past.p, &self.p) {
            past.p.time = self.p.time;
        }
        past.p.camera = self.p.camera;
        self.p = past.p;
        self.selected = past.selected;
        self.continuous = false;
        self.playing = false;
    }

    pub fn at_end(&self) -> bool {
        let (a, b) = self.p.range();
        if self.p.speed > 0. {
            self.p.time >= b
        } else {
            self.p.time <= a
        }
    }

    pub fn toggle_play(&mut self) {
        let (a, b) = self.p.range();
        if !self.playing && self.at_end() {
            self.p.time = if self.p.speed > 0. { a } else { b };
        }
        self.playing = !self.playing && a < b;
    }

    pub fn step(&mut self, forward: bool) {
        self.playing = false;
        self.p.step(forward);
    }

    pub fn add(&mut self, shape: Shape) {
        if let Some(id) = self.p.add(shape) {
            self.selected = Some(id);
            if let Some(obj) = self.p.objects.last_mut() {
                obj.position = self.p.camera.focus;
            }
        }
    }

    pub fn editable(&self) -> bool {
        self.p
            .objects
            .iter()
            .any(|o| Some(o.id) == self.selected && !o.is_axes())
    }

    pub fn duplicate(&mut self) {
        let Some(mut o) = self
            .p
            .objects
            .iter()
            .find(|o| Some(o.id) == self.selected && !o.is_axes())
            .cloned()
        else {
            return;
        };
        if let Some(id) = self.p.add(o.shape) {
            o.id = id;
            o.name.push_str(" copy");
            if let Some(i) = o.channels.iter().position(Option::is_none) {
                o.position[i] = (o.position[i] + 1.).min(simulation_editor::scene::LIMIT);
            }
            *self.p.objects.last_mut().unwrap() = o;
            self.selected = Some(id);
        }
    }

    pub fn delete(&mut self) {
        if self.editable() {
            self.p.remove(self.selected.unwrap());
            self.selected = None;
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn replay_from_the_floor_and_reverse_from_release() {
        let mut d = Document::example(Example::Comparison).unwrap();
        assert!(!d.at_end());
        d.toggle_play();
        assert!(d.playing);
        d.playing = d.p.advance(20.0);
        assert!(d.at_end() && !d.playing);
        d.toggle_play();
        assert!(d.playing && d.p.time == 0.0);
        assert!(!d.dirty());
        d.toggle_play();
        d.p.speed = -1.0;
        d.toggle_play();
        assert!(d.playing && d.p.time == d.p.range().1);
    }

    #[test]
    fn drag_is_one_change_and_undo_preserves_view() {
        let mut d = Document::example(Example::Comparison).unwrap();
        let old = d.p.objects[1].position.x;
        for i in 1..=16 {
            let before = d.snapshot();
            d.p.objects[1].position.x = i as f32;
            d.record(before, true);
        }
        d.p.time = 0.25;
        d.p.camera.yaw = 0.5;
        d.undo(false);
        assert_eq!(d.p.objects[1].position.x, old);
        assert_eq!(d.p.time, 0.25);
        assert_eq!(d.p.camera.yaw, 0.5);
        assert!(!d.can_undo() && !d.dirty());
        d.undo(true);
        assert_eq!(d.p.objects[1].position.x, 16.);
        let before = d.snapshot();
        d.delete();
        d.record(before, false);
        d.undo(false);
        assert_eq!(d.selected, Some(1));
        d.duplicate();
        d.p.validate().unwrap();
    }
    #[test]
    fn save_then_import_and_restore() {
        let mut d = Document::example(Example::Springs).unwrap();
        let path = std::env::temp_dir().join(format!("springs-{}.sim", std::process::id()));
        d.save(&path, false).unwrap();
        let mut loaded = Document::open(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(loaded.p, d.p);
        let before = loaded.snapshot();
        loaded.p.import_csv("t,new\n3,2\n4,3").unwrap();
        loaded.record(before, false);
        loaded.undo(false);
        assert_eq!(loaded.p, d.p);
        loaded.undo(true);
        assert_eq!(loaded.p.range(), (3., 4.));
        loaded.toggle_play();
        assert!(loaded.playing);
    }
}
