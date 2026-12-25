// Draws the commands of a canvas. Every command is one rectangle on the screen; what
// happens inside of it depends on its kind. The arithmetic matches `canvas.rs`.

@group(0) @binding(0) var<uniform> screen: vec4<f32>;
// Letters, packed into one large texture.
@group(0) @binding(1) var atlas: texture_2d<f32>;
// The texture of the meshes, or a picture.
@group(1) @binding(0) var texture: texture_2d<f32>;

struct Fragment {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) bounds: vec4<i32>,
    @location(1) @interpolate(flat) data: vec4<i32>,
    // Two more numbers, the color and the kind.
    @location(2) @interpolate(flat) rest: vec4<i32>,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4<i32>,
    @location(1) data: vec4<i32>,
    @location(2) rest: vec4<i32>,
) -> Fragment {
    let corner = vec2(f32(index & 1u), f32(index >> 1u));
    let at = (vec2<f32>(bounds.xy) + corner * vec2<f32>(bounds.zw)) / screen.xy;
    return Fragment(vec4(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), bounds, data, rest);
}

@fragment
fn fragment(in: Fragment) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(floor(in.position.xy));
    let local = pixel - in.bounds.xy;
    let color = unpack4x8unorm(bitcast<u32>(in.rest.z)).zyx;
    switch in.rest.w {
        case 1: { // mask
            return vec4(color, textureLoad(atlas, in.data.xy + local, 0).a);
        }
        case 2: { // triangle
            let a = side(in.data.xy, in.data.zw, pixel);
            let b = side(in.data.zw, in.rest.xy, pixel);
            let c = side(in.rest.xy, in.data.xy, pixel);
            let inside = min(a, min(b, c)) >= 0 || max(a, max(b, c)) <= 0;
            return vec4(color, select(0.0, 1.0, inside));
        }
        case 3: { // nebula
            return vec4(nebula(vec2<f32>(local), f32(in.data.x) / 1000.0), 1.0);
        }
        case 4: { // picture, with the lowest row first
            let size = vec2<i32>(textureDimensions(texture));
            let place = vec2(local.x, size.y - 1 - local.y);
            // Until there is one with the new size.
            if place.x >= size.x || place.y < 0 {
                return vec4(color, 1.0);
            }
            return vec4(textureLoad(texture, place, 0).rgb, 1.0);
        }
        case 5: { // drum
            return drum(in.position.xy, in.bounds, in.data.xy, color);
        }
        case 6: { // card
            return card(in, color);
        }
        default: { // rectangle
            return vec4(color, 1.0);
        }
    }
}

struct MeshFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) source: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn mesh_vertex(
    @location(0) at: vec2<f32>,
    @location(1) source: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> MeshFragment {
    let place = at / screen.xy;
    let position = vec4(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    return MeshFragment(position, source, color);
}

@fragment
fn mesh_fragment(in: MeshFragment) -> @location(0) vec4<f32> {
    let size = textureDimensions(texture);
    let pixel = min(vec2<u32>(in.source * vec2<f32>(size)), size - 1u);
    return in.color * textureLoad(texture, pixel, 0);
}

fn side(p: vec2<i32>, q: vec2<i32>, pixel: vec2<i32>) -> i32 {
    let center = 2 * (pixel - p) + 1;
    return (q.x - p.x) * center.y - (q.y - p.y) * center.x;
}

// From here on: the drum and its cards, see `canvas/drum.rs`.

const DISTANCE = 3.0;
const LIGHT = -0.5;

fn radius(height: i32) -> f32 {
    return f32(height) / 2.0 / 0.7745967;
}

// The angle that a row shows, and how much smaller things look there than at the front.
// The distance is 0 if there is no drum.
fn drum_line(row: f32, top: i32, height: i32) -> vec2<f32> {
    let y = (row - f32(top) - f32(height) / 2.0) / radius(height);
    let a = y * y + DISTANCE * DISTANCE;
    let b = DISTANCE * (DISTANCE + 1.0);
    let root = b * b - a * (DISTANCE * (DISTANCE + 2.0));
    if root < 0.0 {
        return vec2(0.0, 0.0);
    }
    let distance = (b - sqrt(root)) / a;
    return vec2(atan2(distance * y, DISTANCE + 1.0 - DISTANCE * distance), distance);
}

fn light(angle: f32) -> f32 {
    return max(cos(angle - LIGHT), 0.0);
}

fn drum(at: vec2<f32>, bounds: vec4<i32>, grooves: vec2<i32>, color: vec3<f32>) -> vec4<f32> {
    let line = drum_line(at.y, bounds.y, bounds.w);
    if line.y == 0.0 {
        return vec4(0.0);
    }
    let turn = vec2<f32>(grooves) / 1e6;
    let place = (line.x - turn.x) / turn.y;
    let groove = abs(place - round(place)) * turn.y * radius(bounds.w);
    let bright = light(line.x);
    let gloss = 0.1 * pow(bright, 22.0);
    let half = f32(bounds.z) / 2.0;
    let edge = half - abs((at.x - f32(bounds.x) - half) * line.y);
    var sum = 0.25 + 0.75 * bright - 0.35 * clamp(1.5 - groove, 0.0, 1.0);
    sum += 0.5 * bright * clamp(2.5 - edge, 0.0, 1.0);
    return vec4(color * max(sum, 0.0) + gloss, clamp(edge + 0.5, 0.0, 1.0));
}

fn card(in: Fragment, color: vec3<f32>) -> vec4<f32> {
    let size = vec2(in.data.z >> 16u, in.data.z & 0xffff);
    let angle = f32(in.data.w) / 1e6;
    let scale = f32(size.x) / f32(in.bounds.z);
    let half = f32(in.bounds.z) / 2.0;
    let corner = floor(in.position.xy);
    var sum = 0.0;
    var angles = 0.0;
    // The mask is finer than the screen, so look at four places for each pixel.
    for (var row = 0; row < 2; row++) {
        let line = drum_line(corner.y + 0.25 + 0.5 * f32(row), in.rest.x, in.rest.y);
        if line.y == 0.0 {
            return vec4(0.0);
        }
        angles += line.x;
        let v = (line.x - angle) * radius(in.rest.y) * scale;
        for (var column = 0; column < 2; column++) {
            let x = corner.x + 0.25 + 0.5 * f32(column) - f32(in.bounds.x) - half;
            let at = vec2(x * line.y * scale, v) + vec2<f32>(size) / 2.0;
            sum += mask_strength(at, in.data.xy, size);
        }
    }
    return vec4(color * (0.25 + 0.8 * light(angles / 2.0)), sum / 4.0);
}

// Between the four nearest pixels of the mask.
fn mask_strength(at: vec2<f32>, place: vec2<i32>, size: vec2<i32>) -> f32 {
    let from_corner = at - 0.5;
    let corner = vec2<i32>(floor(from_corner));
    let part = from_corner - floor(from_corner);
    let top = mix(mask_pixel(corner, place, size), mask_pixel(corner + vec2(1, 0), place, size), part.x);
    let bottom =
        mix(mask_pixel(corner + vec2(0, 1), place, size), mask_pixel(corner + 1, place, size), part.x);
    return mix(top, bottom, part.y);
}

fn mask_pixel(at: vec2<i32>, place: vec2<i32>, size: vec2<i32>) -> f32 {
    if any(at < vec2(0)) || any(at >= size) {
        return 0.0;
    }
    return textureLoad(atlas, place + at, 0).a;
}

// From here on: a slowly drifting nebula with stars.

// "Hash without Sine", Copyright (c) 2014 David Hoskins, MIT License, see hash-LICENSE.
fn random(cell: vec2<f32>) -> f32 {
    var p = fract(vec3(cell.xyx) * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

fn noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let f = fract(at);
    let s = f * f * (3.0 - 2.0 * f);
    let top = mix(random(cell), random(cell + vec2(1.0, 0.0)), s.x);
    let bottom = mix(random(cell + vec2(0.0, 1.0)), random(cell + vec2(1.0, 1.0)), s.x);
    return mix(top, bottom, s.y);
}

// Noise at several sizes on top of each other looks like a cloud.
fn cloud(start: vec2<f32>) -> f32 {
    var at = start;
    var strength = 0.5;
    var sum = 0.0;
    for (var n = 0; n < 6; n++) {
        sum += strength * noise(at);
        at = mat2x2(1.6, 1.2, -1.2, 1.6) * at + 17.0;
        strength *= 0.5;
    }
    return sum;
}

fn stars(at: vec2<f32>, size: f32, time: f32) -> f32 {
    let cell = floor(at / size);
    let chance = random(cell);
    if chance < 0.93 {
        return 0.0;
    }
    let place = 0.2 + 0.6 * vec2(random(cell + 7.0), random(cell + 13.0));
    let distance = length(fract(at / size) - place) * size;
    let twinkle = 0.65 + 0.35 * sin(time * (0.5 + 2.0 * chance) + chance * 900.0);
    return twinkle * (chance - 0.93) / 0.07 * exp(-distance * distance * 0.35);
}

fn nebula(pixel: vec2<f32>, time: f32) -> vec3<f32> {
    let at = pixel / screen.y * 2.2;
    let drift = vec2(time * 0.012, time * 0.007);
    // Bending the space with a cloud before looking up the next one makes it swirl.
    let bend = vec2(cloud(at + drift), cloud(at + 5.2 - drift));
    let swirl = vec2(cloud(at + 2.5 * bend + time * 0.02), cloud(at + 2.5 * bend + 8.3));
    let gas = cloud(at + 2.2 * swirl);

    var color = vec3(0.012, 0.018, 0.035);
    color += vec3(0.42, 0.07, 0.09) * pow(gas, 2.5) * 1.5;
    color += vec3(0.03, 0.26, 0.32) * pow(swirl.x, 3.0) * 1.6;
    color += vec3(0.85, 0.45, 0.25) * pow(gas * swirl.y, 3.0) * 2.0;
    let dust = 1.0 - smoothstep(0.45, 0.75, bend.y) * 0.7;
    color *= dust;
    // Far stars move slower than near ones.
    color += stars(pixel + time * 3.0, 38.0, time) * vec3(0.7, 0.8, 1.0) * dust;
    color += stars(pixel + 400.0 + time * 7.0, 110.0, time) * vec3(1.0, 0.93, 0.85) * 1.3;
    return color;
}
