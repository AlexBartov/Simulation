//! Reusable unit meshes. Shapes are scaled and oriented by instance data on the GPU.
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(usize)]
pub enum Mesh {
    Box,
    Sphere,
    Plane,
    Cylinder,
    Cone,
    Helix,
}

pub const COUNT: usize = 6;

#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}
impl Vertex {
    fn new(pos: Vec3, n: Vec3) -> Self {
        Self {
            position: pos.to_array(),
            normal: n.to_array(),
        }
    }
}

fn quad(dst: &mut Vec<Vertex>, v: [Vertex; 4]) {
    dst.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
}

fn face(dst: &mut Vec<Vertex>, p: Vec3, a: Vec3, b: Vec3) {
    let n = a.cross(b).normalize();
    quad(
        dst,
        [p - a - b, p + a - b, p + a + b, p - a + b].map(|v| Vertex::new(v, n)),
    );
}

fn box_mesh() -> Vec<Vertex> {
    let mut dst = Vec::new();
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let a = axis.any_orthonormal_vector() * 0.5;
        let b = axis.cross(a);
        face(&mut dst, axis * 0.5, a, b);
        face(&mut dst, -axis * 0.5, a, -b);
    }
    dst
}

fn surface(n: usize, m: usize, vertex: impl Fn(f32, f32) -> Vertex) -> Vec<Vertex> {
    let mut dst = Vec::with_capacity(n * m * 6);
    let sample = |i: usize, j: usize| vertex(i as f32 / n as f32, j as f32 / m as f32);
    for i in 0..n {
        for j in 0..m {
            quad(
                &mut dst,
                [
                    sample(i, j),
                    sample(i + 1, j),
                    sample(i + 1, j + 1),
                    sample(i, j + 1),
                ],
            );
        }
    }
    dst
}

fn radial(t: f32) -> Vec3 {
    let (s, c) = (TAU * t).sin_cos();
    Vec3::new(c, 0., s)
}

fn cylinder(cone: bool) -> Vec<Vertex> {
    let mut dst = surface(16, 1, |u, v| {
        let r = radial(u);
        let y = if cone { 1.0 } else { 0.0 };
        Vertex::new(
            r * (1.0 - y * v) + Vec3::Y * v,
            (r + Vec3::Y * y).normalize(),
        )
    });
    for i in 0..16 {
        let a = radial(i as f32 / 16.0);
        let b = radial((i + 1) as f32 / 16.0);
        dst.extend([Vec3::ZERO, a, b].map(|pt| Vertex::new(pt, -Vec3::Y)));
        if !cone {
            dst.extend([Vec3::ZERO, b, a].map(|pt| Vertex::new(pt + Vec3::Y, Vec3::Y)));
        }
    }
    dst
}

fn spring(t: f32) -> Vec3 {
    let phase = ((t - 0.10) / 0.80).clamp(0.0, 1.0);
    let envelope = (phase.min(1.0 - phase) * 16.0).clamp(0., 1.);
    radial(phase * 8.) * envelope + Vec3::Y * t
}

pub fn meshes() -> [Vec<Vertex>; COUNT] {
    let mut plane = Vec::new();
    face(&mut plane, Vec3::ZERO, Vec3::Z * 0.5, Vec3::X * 0.5);
    [
        box_mesh(),
        surface(40, 24, |u, v| {
            let (s, c) = ((v - 0.5) * PI).sin_cos();
            let normal = radial(u) * c + Vec3::Y * s;
            Vertex::new(normal, normal)
        }),
        plane,
        cylinder(false),
        cylinder(true),
        surface(240, 8, |t, v| {
            // A circular wire at a nominal spring aspect ratio of 12:1.
            let scale = Vec3::new(1.0, 12.0, 1.0);
            let dir = ((spring(t + 0.0001) - spring(t - 0.0001)) * scale).normalize();
            let along = radial(((t - 0.1) / 0.8).clamp(0., 1.) * 8.);
            let binormal = dir.cross(along).normalize();
            let normal = binormal.cross(dir);
            let (s, c) = (TAU * v).sin_cos();
            let n = normal * c + binormal * s;
            Vertex::new(spring(t) + n * 0.115 / scale, (n * scale).normalize())
        }),
    ]
}

/// Unit cylinders, cones and springs run from the origin to +Y.
pub fn segment(start: Vec3, end: Vec3, radius: f32) -> Option<Mat4> {
    let delta = end - start;
    let length = delta.length();
    if length < 1e-6 || radius <= 0.0 {
        return None;
    }
    let rotation = Quat::from_rotation_arc(Vec3::Y, delta / length);
    Some(Mat4::from_scale_rotation_translation(
        Vec3::new(radius, length, radius),
        rotation,
        start,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meshes_are_finite() {
        for m in meshes() {
            assert_eq!(m.len() % 3, 0);
            for v in m {
                assert!(Vec3::from(v.position).is_finite());
                assert!((Vec3::from(v.normal).length() - 1.0).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn zero_parallel_and_antiparallel() {
        let a = Vec3::splat(1.);
        assert!(segment(a, a, 0.2).is_none());
        for b in [Vec3::Y, -Vec3::Y, Vec3::X, Vec3::new(0.2, 0.4, 0.7)] {
            let transform = segment(a, a + b, 0.2).unwrap();
            assert!(transform.transform_point3(Vec3::Y).distance(a + b) < 1e-4);
        }
    }
}
