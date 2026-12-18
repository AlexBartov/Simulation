use crate::{
    document::Document,
    panels::{rgb, AXIS},
    ACCENT, INK, MUTED,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, PointerButton, Rect, RichText, Sense, Stroke, Ui,
};
use glam::{Vec2, Vec3};
use simulation_editor::{
    project::{Camera, Project},
    render::Renderer,
    scene::{Shape, LIMIT},
    world::World,
};

pub struct Viewport {
    pub renderer: Renderer,
    pub classic: bool,
    pub labels: bool,
    trails: bool,
    pub move_mode: bool,
    moving: bool,
}

impl Viewport {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            renderer: Renderer::new(
                cc.wgpu_render_state
                    .as_ref()
                    .expect("wgpu renderer")
                    .clone(),
            ),
            classic: false,
            labels: true,
            trails: true,
            move_mode: false,
            moving: false,
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, d: &mut Document) {
        let wide = ui.available_width() >= 465.;
        if ui.available_width() > 205. {
            ui.horizontal(|ui| {
                ui.add_space(6.);
                ui.selectable_value(&mut self.move_mode, false, "Orbit");
                ui.selectable_value(&mut self.move_mode, true, "Move");
                ui.separator();
                ui.checkbox(&mut self.labels, "Labels");
                if ui.available_width() > 80. {
                    ui.checkbox(&mut self.trails, "Trails")
                        .on_hover_text("Show the last 0.16 s of motion during playback");
                }
                if wide {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(6.);
                        ui.label(
                            RichText::new(if self.classic {
                                "CLASSIC PHONG"
                            } else {
                                "STUDIO"
                            })
                            .color(MUTED)
                            .size(11.),
                        );
                        ui.colored_label(ACCENT, "3D");
                    });
                }
            });
        }
        let (r, response) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let delta = response.drag_delta();
        let size = Vec2::new(r.width(), r.height());
        let primary = PointerButton::Primary;
        if response.drag_started_by(primary) {
            self.moving = self.move_mode || ui.input(|i| i.modifiers.shift);
        }
        if response.clicked_by(primary) || (response.drag_started_by(primary) && self.moving) {
            let at = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            if let Some(at) = at {
                let w = World::new(&d.p, size, d.selected, self.classic);
                let uv = Vec2::new((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height());
                d.selected = w.pick(uv, &self.renderer.meshes);
            }
        }
        if let Some(touch) = ui
            .input(|i| i.multi_touch())
            .filter(|t| r.contains(t.center_pos))
        {
            let cam = &mut d.p.camera;
            cam.distance = (cam.distance / touch.zoom_delta.max(0.01)).clamp(0.05, 10_000_000.);
            cam.pan(
                touch.translation_delta.x,
                touch.translation_delta.y,
                r.height(),
            );
        } else if response.dragged_by(primary) && self.moving {
            if let Some(id) = d.selected {
                move_object(&mut d.p, id, delta, r.height());
            }
        } else {
            let cam = &mut d.p.camera;
            if response.dragged_by(primary) {
                cam.yaw -= delta.x * 0.008;
                cam.pitch = (cam.pitch + delta.y * 0.008).clamp(-1.55, 1.55);
            } else if response.dragged_by(PointerButton::Secondary)
                || response.dragged_by(PointerButton::Middle)
            {
                cam.pan(delta.x, delta.y, r.height());
            }
        }
        if response.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            let cam = &mut d.p.camera;
            cam.distance = (cam.distance * (-dy * 0.003).exp()).clamp(0.05, 10_000_000.);
        }
        let mut world = World::new(&d.p, size, d.selected, self.classic);
        if self.trails && d.playing {
            world.trails(&d.p);
        }
        let pixel_ratio = ui.ctx().pixels_per_point();
        // Only cap the multisampled 3D target. Keep the UI at native DPI.
        #[cfg(target_arch = "wasm32")]
        let pixel_ratio = pixel_ratio.min(1.5);
        let texture = self.renderer.draw(&world, r.size() * pixel_ratio);
        let painter = ui.painter_at(r);
        painter.image(
            texture,
            r,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        if self.labels && r.width() > 270. {
            annotate(&painter, r, &world, d);
        }
        let at = r.left_bottom() + vec2(12., -12.);
        let hint = if r.width() < 270. {
            ""
        } else if r.width() < 510. {
            "Drag to orbit   /   Pinch to zoom"
        } else if self.move_mode {
            "Drag to move   /   Right drag to pan   /   F to fit"
        } else {
            "Drag to orbit   /   Shift + drag to move   /   Wheel to zoom"
        };
        painter.text(
            at,
            Align2::LEFT_BOTTOM,
            hint,
            FontId::proportional(12.),
            MUTED,
        );
        if r.width() > 510. {
            compass(&painter, r, d.p.camera);
        }
    }
}

fn move_object(p: &mut Project, id: u32, delta: egui::Vec2, h: f32) {
    let Some(i) = p.objects.iter().position(|o| o.id == id && !o.is_axes()) else {
        return;
    };
    let c = p.camera;
    let pos = p.position(&p.objects[i], p.sample(p.time));
    let dir = (c.focus - c.eye()).normalize_or_zero();
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(dir);
    let scale = 2. * (pos - c.eye()).dot(dir) * (c.fov.to_radians() * 0.5).tan() / h.max(1.);
    let shift = (right * delta.x - up * delta.y) * scale;
    let o = &mut p.objects[i];
    for j in 0..3 {
        if o.channels[j].is_none() {
            o.position[j] = (o.position[j] + shift[j]).clamp(-LIMIT, LIMIT);
        }
    }
}

fn compass(p: &egui::Painter, r: Rect, c: Camera) {
    let origin = r.right_top() + vec2(-52., 50.);
    let dir = (c.focus - c.eye()).normalize_or_zero();
    let right = dir.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(dir);
    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        let v = vec2(right.dot(axis), -up.dot(axis));
        p.line_segment([origin, origin + v * 25.], Stroke::new(1.7_f32, AXIS[i]));
        p.text(
            origin + v * 35.,
            Align2::CENTER_CENTER,
            ["X", "Y", "Z"][i],
            FontId::monospace(12.),
            AXIS[i],
        );
    }
    p.circle_filled(origin, 2.8, Color32::WHITE);
}

fn annotate(p: &egui::Painter, r: Rect, w: &World, d: &Document) {
    let screen = |pt: Vec3| {
        w.project(pt)
            .map(|uv| r.min + vec2(uv.x * r.width(), uv.y * r.height()))
    };
    for o in d.p.objects.iter().filter(|o| o.visible && !o.is_axes()) {
        let selected = Some(o.id) == d.selected;
        if !selected && !matches!(o.shape, Shape::Sphere { .. }) {
            continue;
        }
        let pos = w.points[&o.id];
        let Some(center) = screen(pos).filter(|v| r.contains(*v)) else {
            continue;
        };
        let radius = if let Shape::Sphere { radius } = o.shape {
            let cam = d.p.camera;
            let depth = (pos - cam.eye()).dot((cam.focus - cam.eye()).normalize_or_zero());
            radius * r.height() / (2. * depth.max(0.001) * (cam.fov.to_radians() * 0.5).tan())
        } else {
            10.
        };
        if selected && radius < r.height() {
            p.circle_stroke(center, radius + 4., Stroke::new(1.4_f32, ACCENT));
        }
        let c = rgb(o.color);
        let name = if o.channels.iter().any(Option::is_some) {
            let axis = o.channels.iter().position(Option::is_some).unwrap();
            format!("{}  ·  {:.2}", o.name, pos[axis])
        } else {
            o.name.clone()
        };
        let galley = p.layout_no_wrap(name, FontId::proportional(13.), Color32::WHITE);
        let side = if center.x > r.center().x { 1. } else { -1. };
        let anchor = center + vec2(side * (radius + 17.), -radius - 38.);
        let size = galley.size() + vec2(25., 10.);
        let x = if side > 0. {
            anchor.x
        } else {
            anchor.x - size.x
        };
        let at = pos2(
            x.clamp(r.left() + 6., (r.right() - size.x - 6.).max(r.left() + 6.)),
            anchor
                .y
                .clamp(r.top() + 6., (r.bottom() - size.y - 6.).max(r.top() + 6.)),
        );
        let label = Rect::from_min_size(at, size);
        p.line_segment(
            [
                center + vec2(side, -0.5).normalized() * (radius + 5.),
                label.center(),
            ],
            Stroke::new(1_f32, c),
        );
        p.rect_filled(label, 5, INK);
        p.circle_filled(pos2(label.left() + 9., label.center().y), 3., c);
        p.galley(at + vec2(17., 5.), galley, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation_editor::project::Example;
    #[test]
    fn drag_preserves_bound_y_and_axes() {
        let mut p = Example::Comparison.open().unwrap();
        let old = p.objects[1].position;
        move_object(&mut p, 1, vec2(25., 25.), 600.);
        assert_ne!(p.objects[1].position.x, old.x);
        assert_eq!(p.objects[1].position.y, old.y);
        move_object(&mut p, 0, vec2(25., 25.), 600.);
        p.validate().unwrap();
    }
}
