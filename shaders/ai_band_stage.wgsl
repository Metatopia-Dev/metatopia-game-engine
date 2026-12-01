// ─── AI Band Stage Shader ──────────────────────────────────────────────────
// Used by examples/ai_band_videoclip through metatopia_engine::quickstart.
//
// One mesh, five materials selected by `pbr.w`:
//   0 lit      robots, instruments, rig: key + two rim lights, kick flash, sky reflections
//   1 sky      procedural backdrop: stylized black hole (shadow, photon ring, lensed
//              accretion disk with Doppler beaming), lensed stars, frame-dragging grid
//   2 floor    glossy stage with a neon grid pulled into a gravity well, kick ripples
//   3 text     unlit pixels, opacity in `pbr.z`
//   4 beam     translucent light beam, level in `pbr.z`, `uv` = (across, along)
//
// SceneUniform mapping (set in examples/ai_band_videoclip/main.rs):
//   params     x = song time, y = fade, z = section energy, w = beat phase
//   game_data  x = kick pulse, y = snare pulse, z = vocal level, w = seconds since kick
//   extra0     xy = singer xz, zw = guitarist xz
//   extra1     xy = bassist xz, zw = drummer xz
//   hud_info   xy = resolution

struct CameraUniform {
    view_proj: mat4x4<f32>,
    view_position: vec4<f32>,
}

struct SceneUniform {
    sun_direction: vec4<f32>,
    sun_color: vec4<f32>,
    light0_pos: vec4<f32>,
    light0_color: vec4<f32>,
    params: vec4<f32>,
    game_data: vec4<f32>,
    extra0: vec4<f32>,
    extra1: vec4<f32>,
    extra2: vec4<f32>,
    extra3: vec4<f32>,
    hud_info: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var<uniform> scene: SceneUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) pbr: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) pbr: vec4<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.world_pos = in.position;
    out.world_normal = in.normal;
    out.uv = in.uv;
    out.color = in.color;
    out.pbr = in.pbr;
    return out;
}

const TAU: f32 = 6.2831853;
const MAGENTA: vec3<f32> = vec3<f32>(1.0, 0.18, 0.68);
const CYAN: vec3<f32> = vec3<f32>(0.15, 0.85, 1.0);

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Two layers of point stars on the celestial sphere.
fn stars(d: vec3<f32>) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    for (var k = 0; k < 2; k = k + 1) {
        let g = d * (70.0 + 60.0 * f32(k));
        let cell = floor(g) + f32(k) * 17.0;
        let f = fract(g) - 0.5;
        let off = vec3<f32>(hash31(cell + 1.3), hash31(cell + 7.1), hash31(cell + 3.7)) - 0.5;
        let dist = length(f - off * 0.6);
        let lit = step(0.9, hash31(cell)) * (1.0 - smoothstep(0.0, 0.11, dist));
        col = col + lit * mix(vec3<f32>(0.7, 0.8, 1.0), vec3<f32>(1.0, 0.8, 0.7), hash31(cell + 9.0));
    }
    return col;
}

// Everything behind the stage, as a function of view direction.
fn backdrop(d: vec3<f32>) -> vec3<f32> {
    let t = scene.params.x;
    let kick = scene.game_data.x;
    let hole = normalize(vec3<f32>(0.0, 0.36, -1.0));
    let rt = normalize(cross(hole, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, hole);

    // synthwave dusk: magenta haze on the horizon, deep navy overhead
    var col = mix(vec3<f32>(0.16, 0.02, 0.19), vec3<f32>(0.004, 0.006, 0.03), smoothstep(0.0, 0.42, d.y));
    col = col + vec3<f32>(0.9, 0.22, 0.5) * exp(-abs(d.y) * 16.0) * 0.3;

    var star_dir = d;
    var visible = 1.0;
    let c = dot(d, hole);
    if (c > 0.15) {
        // gnomonic coordinates around the hole
        let p = vec2<f32>(dot(d, rt), dot(d, up)) / c;
        let r = length(p);
        let rs = 0.17;

        // light bending: stars near the hole are pushed outwards
        let bend = min(rs * rs * 1.5 / (r * r + 0.0005), 0.85);
        star_dir = normalize(d - (rt * p.x + up * p.y) * bend * c);

        // frame-dragging grid: log-spiral lines of constant radius and angle
        let ang = atan2(p.y, p.x);
        let lr = log(r / rs + 0.05);
        let rings = 1.0 - smoothstep(0.0, 0.035, abs(fract(lr * 2.6 - t * 0.07) - 0.5));
        let spokes = 1.0 - smoothstep(0.0, 0.03, abs(fract(ang * 18.0 / TAU + lr * 0.9 + t * 0.02) - 0.5));
        let web = max(rings, spokes) * exp(-r * 1.1) * smoothstep(rs * 1.1, rs * 2.2, r);
        col = col + CYAN * web * (0.07 + 0.08 * scene.params.z);

        // accretion disk seen nearly edge-on: a flattened ring
        let e = vec2<f32>(p.x, p.y / 0.2);
        let re = length(e);
        let band = smoothstep(1.3 * rs, 1.65 * rs, re) * (1.0 - smoothstep(2.9 * rs, 4.2 * rs, re));
        let da = atan2(e.y, e.x);
        let streaks = 0.55 + 0.45 * sin(re * 150.0 + sin(da * 2.0 - t * 0.9) * 3.0)
            * sin(da * 5.0 - t * 1.6 + 7.0 * rs / max(re, 0.001));
        // approaching side is brighter and bluer
        let beam = 1.0 + 0.8 * e.x / max(re, 0.001);
        let doppler = beam * beam;
        let heat = 1.0 - smoothstep(1.3 * rs, 3.0 * rs, re);
        let hot = mix(vec3<f32>(1.0, 0.25, 0.2), vec3<f32>(1.0, 0.82, 0.6), heat);
        let disk = hot * band * streaks * doppler * (0.75 + 1.3 * kick);

        // the far side of the disk, bent over and under the shadow
        let arc = smoothstep(rs * 1.03, rs * 1.16, r) * (1.0 - smoothstep(rs * 1.2, rs * 1.75, r));
        let lensed = vec3<f32>(1.0, 0.55, 0.3) * arc * (0.35 + 0.3 * doppler) * (0.8 + kick);
        let ring = exp(-pow((r - rs * 1.03) / (rs * 0.04), 2.0));

        let shadow = 1.0 - smoothstep(rs * 0.97, rs * 1.03, r);
        // only the near half of the disk (below the hole) passes in front of the shadow
        let in_front = step(p.y, 0.0);
        visible = 1.0 - shadow;
        col = col * visible;
        col = col + lensed * visible;
        col = col + vec3<f32>(1.0, 0.9, 0.78) * ring * 1.3;
        col = col + disk * (1.0 - shadow * (1.0 - in_front));
        col = col + MAGENTA * visible * 0.03 / (r * r * 5.0 + 0.12);
    }
    col = col + stars(star_dir) * visible * smoothstep(-0.02, 0.12, d.y);
    return col;
}

fn blob(p: vec2<f32>, at: vec2<f32>, size: f32) -> f32 {
    let q = (p - at) / size;
    return exp(-dot(q, q));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = scene.params.x;
    let fade = scene.params.y;
    let energy = scene.params.z;
    let kick = scene.game_data.x;
    let snare = scene.game_data.y;
    let kick_age = scene.game_data.w;
    let id = i32(in.pbr.w + 0.5);

    let to_cam = camera.view_position.xyz - in.world_pos;
    let dist = length(to_cam);
    let V = to_cam / max(dist, 0.0001);

    // floor grid coordinates, pulled towards the well under the drum riser
    let centre = vec2<f32>(0.0, -3.2);
    let rel = in.world_pos.xz - centre;
    let rr = length(rel);
    let warped = rel * (1.0 + 2.2 / (1.0 + rr * rr * 0.05));
    let cell = warped * 0.5;
    let fw = fwidth(cell);

    if (id == 3) {
        return vec4<f32>(in.color * fade, in.pbr.z * fade);
    }
    if (id == 4) {
        let across = 1.0 - abs(in.uv.x);
        let a = across * across * (1.0 - 0.72 * in.uv.y) * in.pbr.z;
        return vec4<f32>(in.color * 1.4 * fade, clamp(a * 0.55, 0.0, 0.6));
    }

    var col: vec3<f32>;
    if (id == 1) {
        col = backdrop(-V);
    } else if (id == 2) {
        // neon grid, anti-aliased, fading into the haze
        let gx = abs(fract(cell.x) - 0.5) / max(fw.x, 0.0001);
        let gy = abs(fract(cell.y) - 0.5) / max(fw.y, 0.0001);
        let lines = clamp(1.6 - min(gx, gy), 0.0, 1.0) * exp(-dist * 0.03);
        let hue = 0.5 + 0.5 * sin(rr * 0.35 - t * 0.8);
        let neon = mix(MAGENTA, CYAN, hue) * lines * (0.35 + 0.5 * energy + 0.9 * kick);
        // a ring runs outwards from the riser on every kick
        let ripple = exp(-pow((rr - kick_age * 16.0) / 0.45, 2.0)) * exp(-kick_age * 3.0);
        // glossy black stage reflecting the sky
        let N = vec3<f32>(0.0, 1.0, 0.0);
        let fres = 0.05 + 0.75 * pow(1.0 - max(dot(N, V), 0.0), 4.0);
        col = backdrop(reflect(-V, N)) * fres + vec3<f32>(0.012, 0.01, 0.02);
        col = col + neon + mix(CYAN, MAGENTA, hue) * ripple * 0.7;
        // pools of light under the band and soft contact shadows under each player
        let p = in.world_pos.xz;
        col = col + vec3<f32>(0.5, 0.25, 0.6) * blob(p, vec2<f32>(0.0, -1.0), 4.5) * (0.05 + 0.1 * kick);
        var shade = blob(p, scene.extra0.xy, 0.45) + blob(p, scene.extra0.zw, 0.45);
        shade = shade + blob(p, scene.extra1.xy, 0.45) + blob(p, scene.extra1.zw, 1.6) * 0.8;
        col = col * (1.0 - 0.75 * clamp(shade, 0.0, 1.0));
    } else {
        var N = normalize(in.world_normal);
        if (dot(N, V) < 0.0) { N = -N; }
        let albedo = in.color;
        let metal = in.pbr.x;
        let rough = in.pbr.y;
        let shin = max(2.0 / (rough * rough + 0.001) - 2.0, 1.0);
        let base = albedo * (1.0 - metal);
        let spec_tint = mix(vec3<f32>(0.04), albedo, metal);

        col = albedo * vec3<f32>(0.035, 0.03, 0.06);
        // key from the front, magenta and cyan rims from behind, amber flash over the kit
        let key = normalize(scene.sun_direction.xyz);
        let rim_l = normalize(vec3<f32>(-0.75, 0.45, -0.6));
        let rim_r = normalize(vec3<f32>(0.75, 0.45, -0.6));
        let key_c = scene.sun_color.rgb * scene.sun_direction.w;
        let rim_lc = MAGENTA * (1.1 + 1.4 * snare) * energy;
        let rim_rc = CYAN * (1.1 + 1.4 * kick) * energy;
        col = col + (base * max(dot(N, key), 0.0)
            + spec_tint * pow(max(dot(N, normalize(key + V)), 0.0), shin)) * key_c;
        col = col + (base * max(dot(N, rim_l), 0.0)
            + spec_tint * pow(max(dot(N, normalize(rim_l + V)), 0.0), shin) * 1.5) * rim_lc;
        col = col + (base * max(dot(N, rim_r), 0.0)
            + spec_tint * pow(max(dot(N, normalize(rim_r + V)), 0.0), shin) * 1.5) * rim_rc;
        let to_light = scene.light0_pos.xyz - in.world_pos;
        let ld = length(to_light);
        let flash = scene.light0_color.rgb * scene.light0_color.w / (ld * ld + 1.0);
        col = col + (base + spec_tint * 0.5) * max(dot(N, to_light / ld), 0.0) * flash;

        // chrome picks up the black hole
        let fres = pow(1.0 - max(dot(N, V), 0.0), 3.0);
        col = col + backdrop(reflect(-V, N)) * spec_tint * (0.35 + 0.65 * fres) * (1.0 - rough * 0.8);
        col = col + albedo * in.pbr.z;
    }

    // stage haze
    if (id != 1) {
        let haze = vec3<f32>(0.11, 0.02, 0.14);
        col = mix(col, haze, 1.0 - exp(-max(dist - 14.0, 0.0) * 0.012));
    }

    // grade: vignette, grain, fade
    let res = max(scene.hud_info.xy, vec2<f32>(1.0, 1.0));
    let uv = in.clip_position.xy / res - 0.5;
    col = col * (1.0 - 0.9 * dot(uv, uv));
    // authored values are display-referred; the render target applies the sRGB curve
    col = pow(aces(col * 1.25), vec3<f32>(1.7));
    col = col + (hash21(in.clip_position.xy + fract(t) * 91.7) - 0.5) * 0.012;
    return vec4<f32>(max(col, vec3<f32>(0.0)) * fade, 1.0);
}
