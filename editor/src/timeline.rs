use crate::{document::Document, panels::rgb, ACCENT, INK, MUTED};
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, DragValue, FontId, RichText, Sense, Stroke, Ui,
};
use simulation_editor::project::Project;

pub fn controls(ui: &mut Ui, d: &mut Document) {
    let (a, b) = d.p.range();
    let small = ui.available_width() < 800.;
    let narrow = ui.available_width() < 475.;
    ui.horizontal(|ui| {
        if narrow {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.spacing_mut().button_padding.x = 4.;
        }
        ui.add_enabled_ui(a < b, |ui| {
            if !narrow && ui.button("|<").on_hover_text("Start").clicked() {
                d.playing = false;
                d.p.time = a;
            }
            if ui
                .button("<")
                .on_hover_text("Previous sample · Left")
                .clicked()
            {
                d.step(false);
            }
            let play = if d.playing {
                "Pause"
            } else if a < b && d.at_end() {
                "Replay"
            } else {
                "Play"
            };
            if ui
                .add(
                    Button::new(RichText::new(play).strong().color(INK))
                        .fill(ACCENT)
                        .min_size(vec2(68., 24.)),
                )
                .on_hover_text("Space")
                .clicked()
            {
                d.toggle_play();
            }
            if ui
                .button(">")
                .on_hover_text("Next sample · Right")
                .clicked()
            {
                d.step(true);
            }
            if !narrow && ui.button(">|").on_hover_text("End").clicked() {
                d.playing = false;
                d.p.time = b;
            }
            ui.separator();
            if ui
                .add(
                    DragValue::new(&mut d.p.time)
                        .speed((b - a) / 1200.)
                        .range(a..=b)
                        .fixed_decimals(3)
                        .suffix(" s"),
                )
                .changed()
            {
                d.playing = false;
            }
            if !narrow {
                ui.monospace(format!("/ {b:.3} s"));
            }
            ui.separator();
            if small {
                ui.menu_button("Speed", |ui| options(ui, d));
            } else {
                options(ui, d);
            }
        });
        if !small {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("TIMELINE").size(11.).strong().color(MUTED));
            });
        }
    });
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 80.), Sense::click_and_drag());
    let painter = ui.painter_at(r);
    painter.rect_filled(r, 5, INK);
    if b <= a {
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Import a CSV with at least two distinct timestamps to play.",
            FontId::proportional(14.),
            MUTED,
        );
        return;
    }
    let plot = r.shrink2(vec2(12., 9.));
    if response.clicked() || response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            d.playing = false;
            let u = ((pos.x - plot.left()) / plot.width()).clamp(0., 1.) as f64;
            d.p.time = (a + u * (b - a)).clamp(a, b);
        }
    }
    for i in 0..=20 {
        let x = plot.left() + plot.width() * i as f32 / 20.;
        painter.vline(
            x,
            plot.y_range(),
            Stroke::new(
                1_f32,
                Color32::from_white_alpha(if i % 5 == 0 { 35 } else { 13 }),
            ),
        );
    }
    let p = &d.p;
    let x = |t: f64| plot.left() + plot.width() * ((t - a) / (b - a)) as f32;
    let lines = channels(p, d.selected);
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    // Use real row timestamps rather than assuming a constant sampling interval.
    let times = p.times();
    let stride = times.len().div_ceil(plot.width().max(1.) as usize * 2);
    let rows: Vec<_> = (0..times.len() - 1)
        .step_by(stride)
        .chain([times.len() - 1])
        .collect();
    for &(_, values, _) in &lines {
        for &i in &rows {
            lo = lo.min(values[i]);
            hi = hi.max(values[i]);
        }
    }
    let y = |v: f64| {
        if hi > lo && (hi - lo).is_finite() {
            plot.bottom() - plot.height() * ((v - lo) / (hi - lo)) as f32
        } else {
            plot.center().y
        }
    };
    let mut legend = plot.right() - 5.;
    for (name, values, c) in lines {
        let mut points = Vec::with_capacity(rows.len() * 2);
        let mut prev = values[0];
        for &i in &rows {
            let tx = x(times[i]);
            if p.hold {
                points.push(pos2(tx, y(prev)));
            }
            points.push(pos2(tx, y(values[i])));
            prev = values[i];
        }
        painter.add(egui::Shape::line(points, Stroke::new(1.7_f32, c)));
        if let Some(value) = p.sample(p.time).and_then(|s| s.read(values)) {
            painter.circle_filled(pos2(x(p.time), y(value)), 4., c);
            let text = format!("{name}  {value:.3}");
            let galley = painter.layout_no_wrap(text, FontId::monospace(12.), c);
            legend -= galley.size().x + 12.;
            let at = pos2(legend, plot.top());
            painter.rect_filled(
                egui::Rect::from_min_size(at, galley.size()).expand(4.),
                3,
                INK,
            );
            painter.galley(at, galley, c);
        }
    }
    painter.vline(x(p.time), r.y_range(), Stroke::new(1.5_f32, Color32::WHITE));
    painter.circle_filled(pos2(x(p.time), r.top() + 4.), 4., Color32::WHITE);
}

fn channels(p: &Project, selected: Option<u32>) -> Vec<(&str, &[f64], Color32)> {
    let mut lines = Vec::new();
    if let Some(t) = &p.table {
        for o in p.objects.iter().filter(|o| Some(o.id) == selected).chain(
            p.objects
                .iter()
                .filter(|o| Some(o.id) != selected && o.visible),
        ) {
            for name in o.channels.iter().flatten() {
                if lines.iter().any(|&(n, _, _)| n == name.as_str()) {
                    continue;
                }
                if let Some(values) = t.values(name) {
                    lines.push((name.as_str(), values, rgb(o.color)));
                    if lines.len() == 3 {
                        return lines;
                    }
                }
            }
        }
    }
    lines
}

fn options(ui: &mut Ui, d: &mut Document) {
    let mut mag = d.p.speed.abs();
    let mut reverse = d.p.speed < 0.;
    if ui
        .add(
            DragValue::new(&mut mag)
                .speed(0.01)
                .range(0.05..=10.)
                .fixed_decimals(2)
                .suffix("x"),
        )
        .changed()
    {
        d.p.speed = mag.copysign(d.p.speed);
    }
    if ui.checkbox(&mut reverse, "Reverse").changed() {
        d.p.speed = -d.p.speed;
    }
    ui.checkbox(&mut d.p.repeat, "Loop");
    ui.checkbox(&mut d.p.hold, "Hold")
        .on_hover_text("Step between samples instead of linear interpolation");
}
