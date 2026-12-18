// A plane receives soft, analytic shadows from the first sixteen visible balls.
fn shadow(point: vec3<f32>, normal: vec3<f32>, light: vec3<f32>) -> f32 {
    var visibility = 1.0;
    for (var i = 0u; i < 16u; i++) {
        let ball = view.spheres[i];
        if (ball.w <= 0.0) { break; }
        let offset = ball.xyz - point;
        let h = dot(offset, normal);
        if (h <= 0.0) { continue; }
        // A broad overhead light keeps the shadow near the landing point.
        // As the ball descends, the penumbra shrinks to a contact shadow.
        let gap = max(h - ball.w, 0.0);
        let tangent = light - normal * dot(light, normal);
        let ray = offset - normal * h - tangent * (0.18 * gap);
        let radius = ball.w + 0.055 * gap;
        let density = 0.74 / (1.0 + 0.12 * gap / ball.w);
        visibility *= 1.0 - density * (1.0 - smoothstep(0.42, 1.5, length(ray) / radius));
    }
    return visibility;
}

@fragment
fn fs_main(in_surface: Surface) -> @location(0) vec4<f32> {
    let point = in_surface.world;
    let eye_ray = normalize(view.eye.xyz - point);
    let key = normalize(vec3<f32>(-0.42, 0.86, 0.32));
    let light = select(key, eye_ray, view.options.z > 0.5);
    var n = normalize(in_surface.normal);
    if (dot(n, eye_ray) < 0.0) { n = -n; }

    let uv = point.xz / view.options.y;
    let pixels = max(fwidth(uv), vec2<f32>(0.00001));
    let d = abs(fract(uv - 0.5) - 0.5) / pixels;
    let grid = (1.0 - smoothstep(0.0, 1.0, min(d.x, d.y))) * view.options.x
        * (1.0 - smoothstep(0.12, 0.5, max(pixels.x, pixels.y)));
    let diffuse = max(dot(n, light), 0.0);
    let rim = pow(1.0 - clamp(dot(eye_ray, n), 0.0, 1.0), 3.0);
    let specular = pow(max(dot(reflect(-light, n), eye_ray), 0.0), 32.0);
    let base = in_surface.base;
    let material = in_surface.style.x;
    var rgb = (0.32 + 0.72 * diffuse) * base + vec3<f32>(0.42 * specular + 0.095 * rim);
    if (view.options.z > 0.5) {
        // Original camera light and Phong coefficients from cubeFragment.glsl.
        rgb = (0.2 + diffuse + 0.6 * specular) * base;
    }
    if (material == 1.0) { rgb = base; } // axes and lines
    if (material == 2.0 || material == 3.0) {
        let strength = shadow(point, n, light);
        if (material == 3.0) {
            let fade = 1.0 - smoothstep(0.3, 1.65, distance(point, view.eye.xyz)/view.options.w);
            rgb = base + vec3<f32>(0.14, 0.17, 0.20) * grid * fade;
        } else {
            rgb = base * (0.42 + 0.49 * diffuse) + vec3<f32>(0.09 * grid);
        }
        rgb *= strength;
    }
    if (in_surface.style.y > 0.5) {
        rgb = mix(rgb, vec3<f32>(0.39, 0.96, 0.79), 0.065 + 0.52 * rim);
    }
    // Scene swatches are sRGB. egui composites native textures as linear RGB.
    let srgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let linear = select(pow((srgb + 0.055) / 1.055, vec3<f32>(2.4)),
                        srgb / 12.92, srgb <= vec3<f32>(0.04045));
    return vec4<f32>(linear, 1.0);
}
