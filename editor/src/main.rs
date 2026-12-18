#[cfg(target_arch = "wasm32")]
mod browser;
mod document;
mod panels;
mod timeline;
mod viewport;

use document::{extension, Document};
use eframe::egui::{self, vec2, Button, Color32, Frame, Key, RichText, Stroke};
use simulation_editor::project::{Example, Project};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use viewport::Viewport;

const ACCENT: Color32 = Color32::from_rgb(92, 226, 194);
const MUTED: Color32 = Color32::from_rgb(149, 173, 196);
const INK: Color32 = Color32::from_rgb(13, 22, 33);
const PANEL: Color32 = Color32::from_rgb(25, 38, 53);

enum Action {
    New,
    Example(Example),
    Open,
    Import,
    Save,
    SaveAs,
    Export,
    Undo,
    Redo,
    Error(String),
    #[cfg(not(target_arch = "wasm32"))]
    Load(PathBuf),
}

struct Editor {
    doc: Document,
    view: Viewport,
    last: Option<f64>,
    message: Option<(String, bool)>,
    compact: bool,
    left: bool,
    right: bool,
}

impl Editor {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_theme(egui::Theme::Dark);
        ctx.style_mut_of(egui::Theme::Dark, |s| {
            s.spacing.item_spacing = vec2(8., 7.);
            s.spacing.button_padding = vec2(9., 5.);
            s.spacing.interact_size.y = 23.;
            s.visuals.panel_fill = PANEL;
            s.visuals.window_fill = PANEL;
            s.visuals.extreme_bg_color = INK;
            s.visuals.faint_bg_color = INK;
            s.visuals.widgets.noninteractive.bg_stroke =
                Stroke::new(1_f32, Color32::from_rgb(46, 63, 82));
            s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(203, 218, 233);
            s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(41, 58, 77);
            s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(41, 58, 77);
            s.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(212, 226, 239);
            s.visuals.selection.bg_fill = Color32::from_rgb(32, 92, 98);
            s.visuals.selection.stroke = Stroke::new(1_f32, ACCENT);
        });
        Self {
            doc: Document::example(Example::TwoBalls).expect("bundled example"),
            view: Viewport::new(cc),
            last: None,
            message: None,
            compact: false,
            left: true,
            right: true,
        }
    }

    fn replace(&mut self, new: Document) {
        if self.doc.dirty() && !confirm_discard() {
            return;
        }
        self.doc = new;
        self.message = None;
    }

    fn action(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Error(e) => return Err(e),
            Action::Undo => self.doc.undo(false),
            Action::Redo => self.doc.undo(true),
            Action::New => self.replace(Document::new(Project::default(), "Untitled".into())),
            Action::Example(which) => self.replace(Document::example(which)?),
            #[cfg(not(target_arch = "wasm32"))]
            Action::Load(path) => {
                if extension(&path) == "csv" {
                    self.message = Some((self.doc.import(&path)?, false));
                } else {
                    self.replace(Document::open(&path)?);
                }
            }
            Action::Open | Action::Import => {
                let csv = matches!(action, Action::Import);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let dialog = rfd::FileDialog::new();
                    let dialog = if csv {
                        dialog.add_filter("CSV", &["csv"])
                    } else {
                        dialog.add_filter("Simulation", &["sim", "model", "csv"])
                    };
                    if let Some(path) = dialog.pick_file() {
                        self.action(Action::Load(path))?;
                    }
                }
                #[cfg(target_arch = "wasm32")]
                browser::pick(csv);
            }
            Action::Save | Action::SaveAs | Action::Export => {
                let model = matches!(action, Action::Export);
                let ext = if model { "model" } else { "sim" };
                let filename = format!("{}.{ext}", self.doc.name);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let path = if matches!(action, Action::Save) && self.doc.path.is_some() {
                        self.doc.path.clone()
                    } else {
                        rfd::FileDialog::new()
                            .add_filter(ext, &[ext])
                            .set_file_name(&filename)
                            .save_file()
                    };
                    if let Some(mut path) = path {
                        if extension(&path).is_empty() {
                            path.set_extension(ext);
                            if path.exists() {
                                return Err(format!(
                                    "{} already exists. Select it in Save As to replace it.",
                                    path.display()
                                ));
                            }
                        }
                        self.message = Some((self.doc.save(&path, model)?, false));
                    }
                }
                #[cfg(target_arch = "wasm32")]
                self.download(&filename, model)?;
            }
        }
        Ok(())
    }

    fn keys(&mut self, ctx: &egui::Context, cmd: &mut Option<Action>) {
        let typing = ctx.wants_keyboard_input();
        ctx.input(|i| {
            // Key down and modifier release can arrive in the same frame.
            // Read the modifiers at the actual press, including on the web.
            for event in &i.events {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                if !modifiers.command {
                    continue;
                }
                match key {
                    Key::O => *cmd = Some(Action::Open),
                    Key::S if modifiers.shift => *cmd = Some(Action::SaveAs),
                    Key::S => *cmd = Some(Action::Save),
                    _ if typing => continue,
                    Key::Z if modifiers.shift => *cmd = Some(Action::Redo),
                    Key::Z => *cmd = Some(Action::Undo),
                    Key::Y => *cmd = Some(Action::Redo),
                    Key::D => self.doc.duplicate(),
                    _ => continue,
                }
                return;
            }
            if typing || i.modifiers.command {
                return;
            }
            let key = |key| i.key_pressed(key);
            if key(Key::Space) {
                self.doc.toggle_play();
            }
            if key(Key::ArrowLeft) {
                self.doc.step(false);
            }
            if key(Key::ArrowRight) {
                self.doc.step(true);
            }
            if key(Key::Home) {
                self.doc.playing = false;
                self.doc.p.time = self.doc.p.range().0;
            }
            if key(Key::End) {
                self.doc.playing = false;
                self.doc.p.time = self.doc.p.range().1;
            }
            if key(Key::F) {
                self.doc.p.fit();
            }
            if key(Key::Delete) || key(Key::Backspace) {
                self.doc.delete();
            }
            if key(Key::Escape) {
                self.doc.selected = None;
            }
            if key(Key::F1) {
                *cmd = Some(Action::Example(Example::Comparison));
            }
            if key(Key::F2) {
                *cmd = Some(Action::Example(Example::Ball));
            }
            if key(Key::F3) {
                *cmd = Some(Action::Example(Example::Springs));
            }
            if key(Key::F4) {
                *cmd = Some(Action::Example(Example::TwoBalls));
            }
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, cmd: &mut Option<Action>, compact: bool) {
        let narrow = ui.available_width() < 510.;
        ui.horizontal(|ui| {
            if narrow {
                ui.spacing_mut().item_spacing.x = 3.;
                ui.spacing_mut().button_padding.x = 5.;
            }
            if !compact {
                ui.label(RichText::new("SIMULATION").size(17.).strong().color(ACCENT));
                ui.separator();
            }
            ui.menu_button("File", |ui| {
                for (title, event) in [
                    ("New scene", Action::New),
                    ("Open...", Action::Open),
                    ("Import CSV...", Action::Import),
                    ("Save project", Action::Save),
                    ("Save as...", Action::SaveAs),
                    ("Export geometry (.model)", Action::Export),
                    ("Undo", Action::Undo),
                    ("Redo", Action::Redo),
                ] {
                    if ui.button(title).clicked() {
                        *cmd = Some(event);
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Examples", |ui| {
                for (n, e) in [
                    (1, Example::Comparison),
                    (2, Example::Ball),
                    (3, Example::Springs),
                    (4, Example::TwoBalls),
                ] {
                    if ui.button(format!("F{n}     {}", e.title())).clicked() {
                        *cmd = Some(Action::Example(e));
                        ui.close_menu();
                    }
                }
            });
            if !compact {
                if ui.button("Open").clicked() {
                    *cmd = Some(Action::Open);
                }
                if ui.button("Save").clicked() {
                    *cmd = Some(Action::Save);
                }
            }
            if !narrow {
                ui.separator();
                if ui
                    .add_enabled(self.doc.can_undo(), Button::new("Undo"))
                    .clicked()
                {
                    *cmd = Some(Action::Undo);
                }
                if ui
                    .add_enabled(self.doc.can_redo(), Button::new("Redo"))
                    .clicked()
                {
                    *cmd = Some(Action::Redo);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.toggle_value(&mut self.right, "Inspector").clicked() && compact {
                    self.left = false;
                }
                if ui.toggle_value(&mut self.left, "Scene").clicked() && compact {
                    self.right = false;
                }
                if !compact {
                    ui.separator();
                    let title = format!(
                        "{}{}",
                        self.doc.name,
                        if self.doc.dirty() { " *" } else { "" }
                    );
                    ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
                }
            });
        });
        if let Some((s, error)) = &self.message {
            let mut close = false;
            ui.horizontal(|ui| {
                close = ui.small_button("Dismiss").clicked();
                ui.colored_label(if *error { panels::AXIS[0] } else { ACCENT }, s);
            });
            if close {
                self.message = None;
            }
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        if ctx.input(|i| i.viewport().close_requested()) && self.doc.dirty() && !confirm_discard() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let now = ctx.input(|i| i.time);
        let dt = (now - self.last.replace(now).unwrap_or(now)).max(0.);
        if self.doc.playing {
            self.doc.playing = self.doc.p.advance(dt);
        }
        let mut cmd = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            cmd = Some(Action::Load(path));
        }
        #[cfg(target_arch = "wasm32")]
        if let Err(e) = self.receive(ctx) {
            self.message = Some((e, true));
        }
        let before = self.doc.snapshot();
        self.keys(ctx, &mut cmd);
        let compact = ctx.screen_rect().width() < 920.;
        if self.compact != compact {
            self.compact = compact;
            self.left = !compact;
            self.right = !compact;
        }
        let panel = || {
            Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 10))
                .fill(PANEL)
                .stroke(Stroke::new(1_f32, Color32::from_rgb(45, 62, 81)))
        };
        egui::TopBottomPanel::top("bar")
            .frame(panel())
            .show(ctx, |ui| {
                self.toolbar(ui, &mut cmd, compact);
            });
        egui::TopBottomPanel::bottom("transport")
            .frame(panel())
            .show(ctx, |ui| {
                timeline::controls(ui, &mut self.doc);
            });
        if self.left {
            egui::SidePanel::left("scene")
                .exact_width(212.)
                .resizable(false)
                .frame(panel())
                .show(ctx, |ui| {
                    panels::scene(ui, &mut self.doc, &mut cmd);
                });
        }
        if self.right {
            egui::SidePanel::right("inspector")
                .exact_width(252.)
                .resizable(false)
                .frame(panel())
                .show(ctx, |ui| {
                    panels::inspector(ui, &mut self.doc, &mut self.view.classic);
                });
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(INK).inner_margin(egui::Margin {
                top: 7,
                ..Default::default()
            }))
            .show(ctx, |ui| {
                self.view.draw(ui, &mut self.doc);
            });
        self.doc.record(before, ctx.input(|i| i.pointer.any_down()));
        if let Some(action) = cmd {
            if let Err(e) = self.action(action) {
                self.message = Some((e, true));
            }
            self.last = None;
            ctx.request_repaint();
        }
        if self.doc.playing {
            ctx.request_repaint();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn confirm_discard() -> bool {
    rfd::MessageDialog::new()
        .set_title("Simulation")
        .set_description("Discard unsaved changes?")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280., 820.])
            .with_min_inner_size([1000., 650.]),
        ..Default::default()
    };
    eframe::run_native(
        "Simulation",
        opts,
        Box::new(|cc| {
            let mut app = Editor::new(cc);
            for arg in std::env::args_os().skip(1) {
                let action = match arg.to_str() {
                    Some("--ball") => Action::Example(Example::Ball),
                    Some("--springs") => Action::Example(Example::Springs),
                    Some("--ml") => Action::Example(Example::Comparison),
                    _ => Action::Load(PathBuf::from(arg)),
                };
                if let Err(e) = app.action(action) {
                    app.message = Some((e, true));
                    break;
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn confirm_discard() -> bool {
    eframe::web_sys::window().is_some_and(|w| {
        w.confirm_with_message("Discard unsaved changes?")
            .unwrap_or(false)
    })
}

#[cfg(target_arch = "wasm32")]
fn main() {}
