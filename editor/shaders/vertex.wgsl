// The second vertex buffer advances once per instance.
struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) x: vec4<f32>,
    @location(3) y: vec4<f32>,
    @location(4) z: vec4<f32>,
    @location(5) origin: vec4<f32>,
    @location(6) color: vec4<f32>,
    @location(7) style: vec4<f32>,
};

fn normal_axis(axis: vec3<f32>) -> vec3<f32> {
    // Inverse transpose for orthogonal axes with nonuniform scale.
    return axis / max(dot(axis, axis), 1e-20);
}

@vertex
fn vs_main(v: Vertex) -> Surface {
    let model = mat4x4<f32>(v.x, v.y, v.z, v.origin);
    let world = model * vec4<f32>(v.position, 1.0);
    let normals = mat3x3<f32>(normal_axis(v.x.xyz), normal_axis(v.y.xyz), normal_axis(v.z.xyz));
    var surface: Surface;
    surface.clip = view.clip_from_world * world;
    surface.world = world.xyz;
    surface.normal = normalize(normals * v.normal);
    surface.base = v.color.rgb;
    surface.style = v.style.xy;
    return surface;
}
