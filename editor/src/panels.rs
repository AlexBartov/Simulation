use crate::{document::Document, Action, ACCENT, MUTED};
use eframe::egui::{self, vec2, Button, Color32, ComboBox, DragValue, RichText, ScrollArea, Ui};
use glam::Vec3;
use simulation_editor::{
    project::{Project, Table},
    scene::{Shape, LIMIT, MAX_OBJECTS},
};
use std::ops::RangeInclusive;

pub const AXIS: [Color32; 3] = [
    Color32::from_rgb(248, 116, 124),
    Color32::from_rgb(93, 220, 171),
    Color32::from_rgb(115, 167, 255),
];
pub fn rgb(c: [f32; 3]) -> Color32 {
    let [r, g, b] = c.map(|x| (255. * x).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn heading(ui: &mut Ui, name: &str) {
    ui.add_space(5.);
    ui.label(RichText::new(name).color(MUTED).strong().size(11.));
}

pub fn scene(ui: &mut Ui, doc: &mut Document, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Scene").size(17.).strong());
        ui.label(RichText::new(doc.p.objects.len().to_string()).color(MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(doc.p.objects.len() < MAX_OBJECTS, |ui| {
                ui.menu_button(RichText::new("+ Add").color(ACCENT), |ui| {
                    for shape in Shape::palette() {
                        if ui.button(shape.name()).clicked() {
                            doc.add(shape);
                            ui.close_menu();
                        }
                    }
                });
            });
        });
    });
    ui.separator();
    ScrollArea::vertical()
        .id_salt("objects")
        .max_height((ui.available_height() - 225.).max(95.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for o in &mut doc.p.objects {
                ui.push_id(o.id, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.visible, "").on_hover_text("Visible");
                        let color = if o.visible { rgb(o.color) } else { MUTED };
                        let (r, _) = ui.allocate_exact_size(vec2(9., 10.), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.3, color);
                        let label = egui::Label::new(RichText::new(&o.name).strong())
                            .truncate()
                            .selectable(false)
                            .sense(egui::Sense::click());
                        let selected = doc.selected == Some(o.id);
                        let f =
                            egui::Frame::new()
                                .inner_margin(5)
                                .corner_radius(4)
                                .fill(if selected {
                                    Color32::from_rgb(35, 67, 81)
                                } else {
                                    Color32::TRANSPARENT
                                });
                        let row = f.show(ui, |ui| {
                            ui.set_width((ui.available_width() - 2.).max(1.));
                            ui.add(label)
                                .on_hover_text(format!("{} · #{}", o.shape.name(), o.id))
                        });
                        if row.inner.clicked()
                            || row.response.interact(egui::Sense::click()).clicked()
                        {
                            doc.selected = Some(o.id);
                        }
                    })
                });
            }
        });
    ui.horizontal(|ui| {
        let editable = doc.editable();
        if ui
            .add_enabled(
                editable && doc.p.objects.len() < MAX_OBJECTS,
                Button::new("Duplicate"),
            )
            .clicked()
        {
            doc.duplicate();
        }
        if ui.add_enabled(editable, Button::new("Delete")).clicked() {
            doc.delete();
        }
    });
    ui.separator();
    heading(ui, "RECORDING");
    if let Some(table) = &doc.p.table {
        ui.label(format!(
            "{} rows  /  {} columns",
            doc.p.times().len(),
            table.names.len()
        ));
        let mut idx = doc.p.clock;
        ui.horizontal(|ui| {
            ui.label("Time");
            ComboBox::from_id_salt("clock")
                .width(ui.available_width() - 5.)
                .selected_text(&table.names[idx])
                .show_ui(ui, |ui| {
                    for (i, c) in table.names.iter().enumerate() {
                        ui.add_enabled_ui(table.is_clock(i), |ui| {
                            ui.selectable_value(&mut idx, i, c);
                        });
                    }
                });
        });
        if idx != doc.p.clock {
            if let Err(e) = doc.p.set_clock(idx) {
                *action = Some(Action::Error(e));
            }
            doc.playing = false;
        }
    } else {
        ui.weak("Load a numeric CSV to animate the scene.");
    }
    if ui.button("Import CSV...").clicked() {
        *action = Some(Action::Import);
    }
    ui.add_space(4.);
    ui.small("Drop a .sim, .model or .csv file here to open it.");
}

fn number(ui: &mut Ui, label: &str, value: &mut f32, range: RangeInclusive<f32>, speed: f64) {
    ui.horizontal(|ui| {
        ui.add_sized([98., 20.], egui::Label::new(label).halign(egui::Align::Min));
        ui.add(
            DragValue::new(value)
                .speed(speed)
                .range(range)
                .max_decimals(5),
        );
    });
}
fn dim(ui: &mut Ui, label: &str, value: &mut f32) {
    number(ui, label, value, 0.0001..=LIMIT, 0.01);
}
fn triple(ui: &mut Ui, xyz: &mut Vec3, lo: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.spacing_mut().interact_size.x = 43.;
        for i in 0..3 {
            ui.colored_label(AXIS[i], ["X", "Y", "Z"][i]);
            ui.add(
                DragValue::new(&mut xyz[i])
                    .speed(0.02)
                    .range(lo..=LIMIT)
                    .max_decimals(3),
            );
        }
    });
}
fn target_selector(ui: &mut Ui, target: &mut Option<u32>, spheres: &[(u32, String)]) {
    let label = spheres
        .iter()
        .find(|(i, _)| Some(*i) == *target)
        .map_or("Free end", |(_, s)| s.as_str());
    ui.horizontal(|ui| {
        ui.label("End");
        ComboBox::from_id_salt("end")
            .selected_text(label)
            .width(160.)
            .show_ui(ui, |ui| {
                ui.selectable_value(target, None, "Free end");
                for (id, name) in spheres {
                    ui.selectable_value(target, Some(*id), name);
                }
            });
    });
}

fn transform(
    ui: &mut Ui,
    o: &mut simulation_editor::scene::Object,
    current: Vec3,
    table: Option<&Table>,
) {
    heading(ui, "POSITION   /   CSV CHANNEL");
    for i in 0..3 {
        ui.horizontal(|ui| {
            ui.colored_label(AXIS[i], ["X", "Y", "Z"][i]);
            let chan = &mut o.channels[i];
            if chan.is_some() {
                ui.add_sized(
                    [70., 22.],
                    egui::Label::new(
                        RichText::new(format!("{:.3}", current[i]))
                            .monospace()
                            .color(ACCENT),
                    )
                    .truncate(),
                );
            } else {
                ui.add_sized(
                    [70., 22.],
                    DragValue::new(&mut o.position[i])
                        .speed(0.02)
                        .range(-LIMIT..=LIMIT)
                        .max_decimals(4),
                );
            }
            if let Some(data) = table {
                ComboBox::from_id_salt(("binding", i))
                    .width(ui.available_width() - 2.)
                    .selected_text(chan.as_deref().unwrap_or("Manual"))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(chan.is_none(), "Manual").clicked() && chan.is_some()
                        {
                            o.position[i] = current[i];
                            *chan = None;
                        }
                        for name in &data.names {
                            if ui
                                .selectable_label(
                                    chan.as_deref()
                                        .is_some_and(|s| s.eq_ignore_ascii_case(name)),
                                    name,
                                )
                                .clicked()
                            {
                                *chan = Some(name.clone());
                            }
                        }
                    });
            } else {
                ui.weak("Manual");
            }
        });
    }
}
fn geometry(ui: &mut Ui, shape: &mut Shape, spheres: &[(u32, String)]) {
    heading(ui, "GEOMETRY");
    match shape {
        Shape::Axes { min, max } => {
            ui.label("Minimum");
            triple(ui, min, -LIMIT);
            ui.label("Maximum");
            triple(ui, max, -LIMIT);
            for i in 0..3 {
                if min[i] >= max[i] {
                    min[i] = min[i].min(LIMIT - 1.);
                    max[i] = min[i] + 1.;
                }
            }
        }
        Shape::Sphere { radius } => dim(ui, "Radius", radius),
        Shape::Cube { size } | Shape::Bracket { size } => {
            dim(ui, "Width", &mut size.x);
            dim(ui, "Height", &mut size.y);
            dim(ui, "Depth", &mut size.z);
        }
        Shape::Plane { size, angles } => {
            dim(ui, "Width", &mut size.x);
            dim(ui, "Depth", &mut size.y);
            ui.label("Rotation in degrees");
            triple(ui, angles, -LIMIT);
        }
        Shape::Line {
            height,
            width,
            target,
        } => {
            target_selector(ui, target, spheres);
            ui.add_enabled_ui(target.is_none(), |ui| dim(ui, "Height", height));
            dim(ui, "Width (px)", width);
        }
        Shape::Spiral {
            height,
            radius,
            target,
        } => {
            target_selector(ui, target, spheres);
            ui.add_enabled_ui(target.is_none(), |ui| dim(ui, "Height", height));
            dim(ui, "Radius", radius);
        }
    }
}

fn object(ui: &mut Ui, p: &mut Project, id: u32) {
    let Some(i) = p.objects.iter().position(|o| o.id == id) else {
        return;
    };
    let spheres: Vec<_> = p
        .objects
        .iter()
        .filter(|o| matches!(o.shape, Shape::Sphere { .. }))
        .map(|o| (o.id, format!("{}  #{}", o.name, o.id)))
        .collect();
    let at = p.position(&p.objects[i], p.sample(p.time));
    let o = &mut p.objects[i];
    ui.horizontal(|ui| {
        ui.label(RichText::new(o.shape.name()).color(ACCENT).strong());
        ui.weak(format!("#{}", o.id));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut srgb = o.color.map(|v| (v * 255.).round() as u8);
            if ui.color_edit_button_srgb(&mut srgb).changed() {
                o.color = srgb.map(|v| v as f32 / 255.);
            }
            ui.label("Color");
        });
    });
    ui.add(
        egui::TextEdit::singleline(&mut o.name)
            .desired_width(f32::INFINITY)
            .hint_text("Object name"),
    );
    if o.name.trim().is_empty() || o.name.contains('|') {
        ui.colored_label(AXIS[0], "Enter a name without | to save.");
    }
    if !o.is_axes() {
        transform(ui, o, at, p.table.as_deref());
    }
    geometry(ui, &mut o.shape, &spheres);
}

pub fn inspector(ui: &mut Ui, doc: &mut Document, classic: &mut bool) {
    ui.label(RichText::new("Inspector").size(17.).strong());
    ui.separator();
    ScrollArea::vertical()
        .id_salt("properties")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(id) = doc.selected {
                ui.push_id(id, |ui| object(ui, &mut doc.p, id));
            } else {
                ui.weak("Pick an object in the scene to edit its properties.");
            }
            ui.add_space(6.);
            ui.separator();
            heading(ui, "VIEWPORT");
            ui.horizontal(|ui| {
                ui.checkbox(&mut doc.p.grid, "Grid");
                ui.checkbox(classic, "Classic Phong")
                    .on_hover_text("Camera light from the original GLSL shader");
            });
            ui.horizontal(|ui| {
                if ui.button("Fit scene").on_hover_text("F").clicked() {
                    doc.p.fit();
                }
                if ui.button("Front").clicked() {
                    doc.p.camera.yaw = 0.;
                    doc.p.camera.pitch = 0.;
                }
                if ui.button("Reset").clicked() {
                    doc.p.camera = Default::default();
                    doc.p.fit();
                }
            });
            ui.collapsing("Camera", |ui| {
                let c = &mut doc.p.camera;
                number(ui, "Field of view", &mut c.fov, 10.0..=110.0, 0.2);
                number(ui, "Distance", &mut c.distance, 0.05..=10_000_000., 0.05);
                number(ui, "Near", &mut c.near, 0.001..=c.far * 0.999, 0.001);
                number(ui, "Far", &mut c.far, c.near * 1.001..=100_000_000., 1.);
                ui.label("Look at");
                triple(ui, &mut c.focus, -LIMIT);
            });
        });
}
