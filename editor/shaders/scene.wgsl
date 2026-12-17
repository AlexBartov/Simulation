// Both stages share this layout. World positions are Y-up, depth is in [0,1].
struct View {
    clip_from_world: mat4x4<f32>,
    eye: vec4<f32>,
    // Grid enabled, grid spacing, headlight enabled, camera distance.
    options: vec4<f32>,
    spheres: array<vec4<f32>, 16>,
};
@group(0) @binding(0) var<uniform> view: View;

struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) base: vec3<f32>,
    @location(3) @interpolate(flat) style: vec2<f32>,
};
