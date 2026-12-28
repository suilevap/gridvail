// Bloom and haze over the text renderer: see `light.rs`. Added to what is
// already drawn. Both are baked per cell into the glow texture, so this
// reads it once a pixel at the floor point the pixel shows, filtered
// linearly between cells by the GPU.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import gridvail::view::{frame_uv, on_texture, to_map}

// xy: the map point at the screen centre, z: rotation, w: zoom.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> camera: vec4<f32>;
// xy: the view's offset in cells, z: cell px.
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> offset: vec4<f32>;
// xy: the glow texture's frame origin, zw: its size in cells.
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame: vec4<f32>;
// The light in the air above each frame cell.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var glow: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var glow_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let map = to_map(in.world_position.xy, camera, offset.xy, offset.z);
    let uv = frame_uv(map, frame.xy, frame.zw);
    let air = textureSampleLevel(glow, glow_sampler, uv, 0.0).rgb;
    // A sparse field of dots and crosses at grid intersections. Keep it
    // anchored to the map so it tracks both camera turns and movement.
    let joint = abs(fract(map) - 0.5) * offset.z * camera.w;
    let near = min(joint.x, joint.y);
    let far = max(joint.x, joint.y);
    let major = all(fract(floor(map) * 0.25) == vec2<f32>(0.0));
    let radius = select(1.0, 4.0, major);
    let mark = (1.0 - smoothstep(0.4, 1.1, near)) * (1.0 - smoothstep(radius - 0.5, radius, far));
    let ink = vec3<f32>(0.014, 0.008, 0.009) * mark * select(0.45, 1.0, major) * min(camera.w, 1.0);

    // Overlapping lamps can wash out the glyphs underneath this additive
    // layer. Keep ordinary lantern light and roll off brighter peaks,
    // scaling all channels together to preserve the colour of the glow.
    let peak = max(air.r, max(air.g, air.b));
    let excess = max(peak - 0.065, 0.0);
    let glow = air * ((peak - excess + excess / (1.0 + 30.0 * excess)) / max(peak, 0.00001));

    // Cut a fine seam into the lantern haze along each cell edge.
    let tile = 0.76 + 0.24 * smoothstep(0.0, 1.4, near);
    return vec4<f32>(ink + select(vec3<f32>(0.0), glow * tile, on_texture(uv)), 1.0);
}
