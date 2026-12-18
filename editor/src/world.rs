//! Generate draw instances and pick directly against the same geometry.
use crate::mesh::{segment, Mesh, Vertex, COUNT};
use crate::project::{Camera, Project};
use crate::scene::Shape;
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use std::collections::HashMap;

#[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
#[repr(C)]
pub struct Instance {
    pub model: [[f32; 4]; 4],
    pub color: [f32; 4],
    pub style: [f32; 4],
}

#[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
#[repr(C)]
pub struct View {
    matrix: [[f32; 4]; 4],
    eye: [f32; 4],
    options: [f32; 4],
    spheres: [[f32; 4]; 16],
}

pub struct World {
    pub batches: [Vec<Instance>; COUNT],
    owners: [Vec<Option<u32>>; COUNT],
    pub view: View,
    pub points: HashMap<u32, Vec3>,
    pub clip: Mat4,
    camera: Camera,
}

const SOLID: f32 = 0.;
const FLAT: f32 = 1.;
const FLOOR: f32 = 2.;
const GRID: f32 = 3.;
pub const BACKGROUND: [f32; 3] = [0.063, 0.102, 0.149];

impl World {
    pub fn new(project: &Project, size: Vec2, selected: Option<u32>, headlight: bool) -> Self {
        let cam = project.camera;
        let clip = cam.matrix(size.x / size.y);
        let unit = 2. * cam.distance * (cam.fov.to_radians() * 0.5).tan() / size.y;
        let spacing = 10.0_f32.powf((cam.distance / 12.).log10().round());
        let points = project.positions();
        let mut world = Self {
            points,
            clip,
            camera: cam,
            batches: Default::default(),
            owners: Default::default(),
            view: View {
                matrix: clip.to_cols_array_2d(),
                eye: cam.eye().extend(1.).to_array(),
                options: [
                    project.grid as u8 as f32,
                    spacing,
                    headlight as u8 as f32,
                    cam.distance,
                ],
                spheres: [[0.; 4]; 16],
            },
        };
        let mut casters = 0;
        let mut plane_y = None;
        let mut floor_y = 0_f32;
        for obj in project.objects.iter().filter(|o| o.visible) {
            let pos = world.points[&obj.id];
            floor_y = floor_y.min(match obj.shape {
                Shape::Bracket { size } | Shape::Cube { size } => pos.y - size.y * 0.5,
                Shape::Sphere { radius } => pos.y - radius,
                _ => 0.,
            });
            let id = Some(obj.id);
            let active = id == selected;
            let color = obj.color;
            let trs = |scale| Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, pos);
            match obj.shape {
                Shape::Sphere { radius } => {
                    world.add(
                        Mesh::Sphere,
                        trs(Vec3::splat(radius)),
                        color,
                        id,
                        SOLID,
                        active,
                    );
                    if casters < world.view.spheres.len() {
                        world.view.spheres[casters] = pos.extend(radius).to_array();
                        casters += 1;
                    }
                }
                Shape::Cube { size } => world.add(Mesh::Box, trs(size), color, id, SOLID, active),
                Shape::Plane { size, angles } => {
                    let rot = Quat::from_euler(
                        EulerRot::XYZ,
                        angles.x.to_radians(),
                        angles.y.to_radians(),
                        angles.z.to_radians(),
                    );
                    let mat = Mat4::from_scale_rotation_translation(
                        Vec3::new(size.x, 1., size.y),
                        rot,
                        pos,
                    );
                    world.add(Mesh::Plane, mat, color, id, FLOOR, active);
                    if angles.x == 0. && angles.z == 0. {
                        plane_y = Some(pos.y);
                    }
                }
                Shape::Bracket { size } => {
                    let thickness = (size.min_element() * 0.045).min(size.x * 0.25);
                    let mut slab = |scale, offset| {
                        world.add(
                            Mesh::Box,
                            Mat4::from_translation(offset) * trs(scale),
                            color,
                            id,
                            SOLID,
                            active,
                        )
                    };
                    slab(
                        Vec3::new(size.x, thickness, size.z),
                        -Vec3::Y * (size.y - thickness) * 0.5,
                    );
                    for side in [-1., 1.] {
                        slab(
                            Vec3::new(thickness, size.y, size.z),
                            Vec3::X * side * (size.x - thickness) * 0.5,
                        );
                    }
                }
                Shape::Line { height, target, .. } | Shape::Spiral { height, target, .. } => {
                    let end = target
                        .and_then(|key| world.points.get(&key).copied())
                        .unwrap_or(pos + Vec3::Y * height);
                    let (shape, radius, style) = match obj.shape {
                        Shape::Line { width, .. } => {
                            (Mesh::Cylinder, unit * width.max(1.0) * 0.5, FLAT)
                        }
                        Shape::Spiral { radius, .. } => (Mesh::Helix, radius, SOLID),
                        _ => unreachable!(),
                    };
                    if let Some(mat) = segment(pos, end, radius) {
                        world.add(shape, mat, color, id, style, active);
                    }
                }
                Shape::Axes { min, max } => {
                    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                        let tint = [[0.96, 0.34, 0.39], [0.20, 0.82, 0.61], [0.32, 0.59, 1.0]][i];
                        let tip = axis * max[i];
                        let head = tip - axis * (unit * 10.).min((max[i] - min[i]) * 0.2);
                        let shaft = if color == [0.; 3] {
                            [0.35, 0.44, 0.54]
                        } else {
                            color
                        };
                        if let Some(mat) = segment(axis * min[i], head, unit * 0.58) {
                            world.add(Mesh::Cylinder, mat, shaft, id, FLAT, active);
                        }
                        if let Some(mat) = segment(head, tip, unit * 3.0) {
                            world.add(Mesh::Cone, mat, tint, id, FLAT, active);
                        }
                    }
                }
            }
        }
        if project.grid {
            let y = plane_y.unwrap_or(floor_y) - unit * 0.3;
            let center = Vec3::new(cam.focus.x, y, cam.focus.z);
            let span = cam.distance * 5.0;
            let mat = Mat4::from_scale_rotation_translation(
                Vec3::new(span, 1., span),
                Quat::IDENTITY,
                center,
            );
            world.add(Mesh::Plane, mat, BACKGROUND, None, GRID, false);
        }
        world
    }

    /// Sample the previous 160 ms of the recording in playback order. The
    /// traces use depth testing but have no owner, so they cannot be picked.
    pub fn trails(&mut self, project: &Project) {
        if project.hold || project.table.is_none() {
            return;
        }
        let (start, end) = project.range();
        let dt = 0.02 * project.speed.signum();
        for o in project.objects.iter().filter(|o| o.visible) {
            let Shape::Sphere { radius } = o.shape else {
                continue;
            };
            if o.channels.iter().all(Option::is_none) {
                continue;
            }
            let mut from = self.points[&o.id];
            for i in 1..=8 {
                let t = project.time - dt * i as f64;
                if !(start..=end).contains(&t) {
                    break;
                }
                let to = project.position(o, project.sample(t));
                let fade = (9 - i) as f32 / 8.0;
                if let Some(model) = segment(from, to, radius * 0.22 * fade) {
                    let color = Vec3::from(BACKGROUND).lerp(Vec3::from(o.color), fade);
                    self.add(Mesh::Cylinder, model, color.to_array(), None, FLAT, false);
                }
                from = to;
            }
        }
    }

    fn add(
        &mut self,
        mesh: Mesh,
        model: Mat4,
        c: [f32; 3],
        id: Option<u32>,
        kind: f32,
        selected: bool,
    ) {
        self.batches[mesh as usize].push(Instance {
            model: model.to_cols_array_2d(),
            color: [c[0], c[1], c[2], 1.],
            style: [kind, selected as u8 as f32, 0., 0.],
        });
        self.owners[mesh as usize].push(id);
    }

    pub fn project(&self, point: Vec3) -> Option<Vec2> {
        let clip = self.clip * point.extend(1.);
        if clip.w <= 0. || clip.z < 0. || clip.z > clip.w {
            return None;
        }
        let ndc = clip.truncate().truncate() / clip.w;
        Some(ndc * Vec2::new(0.5, -0.5) + Vec2::splat(0.5))
    }

    pub fn ray(&self, uv: Vec2) -> Vec3 {
        let ndc = uv * Vec2::new(2., -2.) + Vec2::new(-1., 1.);
        let point = self.clip.inverse().project_point3(ndc.extend(0.5));
        (point - self.camera.eye()).normalize_or_zero()
    }

    pub fn pick(&self, uv: Vec2, meshes: &[Vec<Vertex>; COUNT]) -> Option<u32> {
        let origin = self.camera.eye();
        let ray = self.ray(uv);
        let mut best = f32::INFINITY;
        let mut picked = None;
        for (i, mesh) in meshes.iter().enumerate() {
            for (obj, id) in self.batches[i].iter().zip(&self.owners[i]) {
                let Some(id) = id else { continue };
                let inv = Mat4::from_cols_array_2d(&obj.model).inverse();
                let p = inv.transform_point3(origin);
                // Keep the length so depth stays comparable across scaled instances.
                let d = inv.transform_vector3(ray);
                let denom = d.length_squared();
                if denom <= 0. || (p + d * (-p.dot(d) / denom).max(0.)).length_squared() > 4.0 {
                    continue;
                }
                for triangle in mesh.chunks_exact(3) {
                    let a = Vec3::from(triangle[0].position);
                    let ab = Vec3::from(triangle[1].position) - a;
                    let ac = Vec3::from(triangle[2].position) - a;
                    let h = d.cross(ac);
                    let det = ab.dot(h);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let s = p - a;
                    let u = s.dot(h) / det;
                    if !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let q = s.cross(ab);
                    let v = d.dot(q) / det;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = ac.dot(q) / det;
                    if t > 0.0 && t < best && self.project(origin + ray * t).is_some() {
                        picked = Some(*id);
                        best = t;
                    }
                }
            }
        }
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mesh::meshes, project::Example};
    #[test]
    fn trails_follow_the_recording_in_both_directions() {
        let mut p = Example::Comparison.open().unwrap();
        p.time = 1.0;
        for speed in [1.0, -1.0] {
            p.speed = speed;
            let mut w = World::new(&p, Vec2::splat(600.), None, false);
            let index = Mesh::Cylinder as usize;
            let first = w.batches[index].len();
            w.trails(&p);
            let segment = Mat4::from_cols_array_2d(&w.batches[index][first].model);
            let end = segment.transform_point3(Vec3::Y);
            assert!((end.y - w.points[&1].y) * speed as f32 > 0.0);
            assert_eq!(w.owners[index][first], None);
        }
    }

    #[test]
    fn pick_visible_comparison_balls() {
        let mut p = Example::Comparison.open().unwrap();
        let meshes = meshes();
        for t in [0., 1.4, 2.5, 3.46, 7.5] {
            p.time = t;
            let scene = World::new(&p, Vec2::new(900., 540.), None, false);
            for id in [1, 2] {
                let center = scene.project(scene.points[&id]).unwrap();
                assert_eq!(scene.pick(center, &meshes), Some(id));
            }
        }
    }

    #[test]
    fn springs_track_the_animated_centers() {
        let mut p = Example::Springs.open().unwrap();
        for t in [0., 0.75, 2.25, 4.0] {
            p.time = t;
            let scene = World::new(&p, Vec2::splat(600.), None, false);
            for (inst, id) in scene.batches[Mesh::Helix as usize].iter().zip([5, 4]) {
                let model = Mat4::from_cols_array_2d(&inst.model);
                assert!(model.transform_point3(Vec3::Y).distance(scene.points[&id]) < 1e-4);
            }
        }
    }
}
