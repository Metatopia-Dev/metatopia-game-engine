//! The stage: four robot musicians, their instruments, the light rig, the camera edit and the
//! karaoke lyrics, rebuilt as one dynamic mesh per frame from the score in `song.rs`.
//!
//! Arms and legs are posed with the engine's analytic `TwoBoneIk` solver. Every motion is a
//! pure function of song time, so a frame rendered in isolation matches the same frame of a
//! full run (the capture script relies on that to render in chunks).

use crate::font;
use crate::song::*;
use cgmath::{InnerSpace, Matrix4, Rad, Vector3, vec3};
use metatopia_engine::animation::TwoBoneIk;
use metatopia_engine::quickstart::GameVertex;
use std::f32::consts::{PI, TAU};

type V3 = Vector3<f32>;
type M4 = Matrix4<f32>;

// Material ids understood by `shaders/ai_band_stage.wgsl` (stored in `pbr.w`)
const LIT: f32 = 0.0;
const SKY: f32 = 1.0;
const FLOOR: f32 = 2.0;
const TEXT: f32 = 3.0;
const BEAM: f32 = 4.0;

#[derive(Clone, Copy)]
struct Mat {
    c: [f32; 3],
    metal: f32,
    rough: f32,
    emis: f32,
    id: f32,
}

fn lit(c: [f32; 3], metal: f32, rough: f32) -> Mat {
    Mat {
        c,
        metal,
        rough,
        emis: 0.0,
        id: LIT,
    }
}
fn glow(c: [f32; 3], emis: f32) -> Mat {
    Mat {
        c,
        metal: 0.0,
        rough: 0.6,
        emis,
        id: LIT,
    }
}

const CHROME: [f32; 3] = [0.78, 0.8, 0.86];
const DARK: [f32; 3] = [0.016, 0.016, 0.022];
const CYAN: [f32; 3] = [0.15, 0.85, 1.0];
const MAGENTA: [f32; 3] = [1.0, 0.18, 0.68];
const VIOLET: [f32; 3] = [0.55, 0.35, 1.0];
const AMBER: [f32; 3] = [1.0, 0.58, 0.14];

fn xf(m: &M4, p: V3) -> V3 {
    (m * p.extend(1.0)).truncate()
}
fn xn(m: &M4, n: V3) -> V3 {
    (m * n.extend(0.0)).truncate()
}
fn tr(p: V3) -> M4 {
    M4::from_translation(p)
}
fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
fn lerp(a: V3, b: V3, u: f32) -> V3 {
    a + (b - a) * u
}
fn arr(v: V3) -> [f32; 3] {
    [v.x, v.y, v.z]
}
/// Decaying pulse for an event `age` seconds ago (0 if it has not happened yet).
fn pulse(age: Option<f32>, rate: f32) -> f32 {
    age.map_or(0.0, |a| (-a * rate).exp())
}

// ─── Mesh building ─────────────────────────────────────────────────────────

#[derive(Default)]
struct Mesh {
    v: Vec<GameVertex>,
    i: Vec<u32>,
}

impl Mesh {
    fn vert(&mut self, p: V3, n: V3, uv: [f32; 2], m: Mat) -> u32 {
        self.v.push(GameVertex {
            position: arr(p),
            normal: arr(n),
            uv,
            color: m.c,
            pbr: [m.metal, m.rough, m.emis, m.id],
        });
        self.v.len() as u32 - 1
    }

    fn quad(&mut self, p: [V3; 4], n: V3, m: Mat) {
        let uvs = [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]];
        let b = self.v.len() as u32;
        for k in 0..4 {
            self.vert(p[k], n, uvs[k], m);
        }
        self.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    /// Box with half-extents `h`, placed by `t`.
    fn boxm(&mut self, t: &M4, h: V3, m: Mat) {
        let axes = [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)];
        let hs = [h.x, h.y, h.z];
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            for sign in [-1.0f32, 1.0] {
                let n = axes[a] * sign;
                let c = n * hs[a];
                let (du, dv) = (axes[u] * hs[u], axes[v] * hs[v]);
                let corners = [c - du - dv, c + du - dv, c + du + dv, c - du + dv];
                self.quad(corners.map(|p| xf(t, p)), xn(t, n), m);
            }
        }
    }

    /// Square-section beam from `a` to `b` (limbs, necks, stands, sticks).
    fn limb(&mut self, a: V3, b: V3, th: f32, m: Mat) {
        let d = b - a;
        let len = d.magnitude();
        if len < 1e-5 {
            return;
        }
        let y = d / len;
        let reference = if y.y.abs() > 0.95 {
            vec3(1.0, 0.0, 0.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let x = reference.cross(y).normalize();
        let z = x.cross(y);
        let mid = (a + b) * 0.5;
        let t = M4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), mid.extend(1.0));
        self.boxm(&t, vec3(th, len * 0.5, th), m);
    }

    /// Cylinder along local Y with half-height `hh`; `cap` is the material of both end caps.
    fn cyl(&mut self, t: &M4, r: f32, hh: f32, seg: usize, side: Mat, cap: Mat) {
        let ring = |k: usize| {
            let a = TAU * k as f32 / seg as f32;
            vec3(a.cos(), 0.0, a.sin())
        };
        for k in 0..seg {
            let (d0, d1) = (ring(k), ring(k + 1));
            let up = vec3(0.0, hh, 0.0);
            let p = [d0 * r - up, d1 * r - up, d1 * r + up, d0 * r + up];
            self.quad(p.map(|q| xf(t, q)), xn(t, (d0 + d1).normalize()), side);
            for sign in [-1.0f32, 1.0] {
                let n = xn(t, vec3(0.0, sign, 0.0));
                let c = self.vert(xf(t, up * sign), n, [0.0, 0.0], cap);
                let a = self.vert(xf(t, d0 * r + up * sign), n, [1.0, 0.0], cap);
                let b = self.vert(xf(t, d1 * r + up * sign), n, [1.0, 1.0], cap);
                self.i.extend_from_slice(&[c, a, b]);
            }
        }
    }

    fn sphere(&mut self, c: V3, r: f32, m: Mat) {
        let (seg, rings) = (12usize, 8usize);
        let base = self.v.len() as u32;
        for j in 0..=rings {
            let th = PI * j as f32 / rings as f32;
            for i in 0..=seg {
                let ph = TAU * i as f32 / seg as f32;
                let n = vec3(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
                self.vert(c + n * r, n, [0.0, 0.0], m);
            }
        }
        let w = seg as u32 + 1;
        for j in 0..rings as u32 {
            for i in 0..seg as u32 {
                let a = base + j * w + i;
                let b = a + w;
                self.i.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
    }
}

// ─── Robots ────────────────────────────────────────────────────────────────

/// Pose in the robot's own frame: facing +Z, right hand on -X, feet on y = 0.
struct Pose {
    hip_y: f32,
    sway: f32,
    lean: f32,
    head_pitch: f32,
    head_yaw: f32,
    hand_r: V3,
    hand_l: V3,
    foot_r: V3,
    foot_l: V3,
    mouth: f32,
    beat: f32,
}

const UPPER_ARM: f32 = 0.34;
const FOREARM: f32 = 0.34;
const THIGH: f32 = 0.46;
const SHIN: f32 = 0.46;

fn ik(root: V3, target: V3, pole: V3, a: f32, b: f32) -> (V3, V3) {
    let (mid, end) = TwoBoneIk::solve(arr(root), arr(target), arr(pole), a, b);
    (V3::from(mid), V3::from(end))
}

/// Draw one robot; returns its (right, left) hand positions in world space.
fn robot(m: &mut Mesh, base: &M4, p: &Pose, shell: [f32; 3], accent: [f32; 3]) -> (V3, V3) {
    let body = lit(shell, 0.85, 0.32);
    let joint = lit(DARK, 0.6, 0.45);
    let pelvis = vec3(p.sway, p.hip_y, 0.0);
    let torso = base * tr(pelvis) * M4::from_angle_x(Rad(p.lean)) * M4::from_angle_z(Rad(-p.sway * 0.6));

    m.boxm(&(torso * tr(vec3(0.0, 0.02, 0.0))), vec3(0.19, 0.09, 0.13), joint);
    m.boxm(&(torso * tr(vec3(0.0, 0.36, 0.0))), vec3(0.25, 0.26, 0.15), body);
    // chest core: breathes with the beat
    m.boxm(
        &(torso * tr(vec3(0.0, 0.4, 0.155))),
        vec3(0.09, 0.09, 0.008),
        glow(accent, 1.2 + 2.5 * p.beat),
    );
    m.limb(
        xf(&torso, vec3(0.0, 0.62, 0.0)),
        xf(&torso, vec3(0.0, 0.72, 0.0)),
        0.05,
        joint,
    );

    let head = torso
        * tr(vec3(0.0, 0.72, 0.0))
        * M4::from_angle_y(Rad(p.head_yaw))
        * M4::from_angle_x(Rad(p.head_pitch))
        * tr(vec3(0.0, 0.17, 0.02));
    m.boxm(&head, vec3(0.17, 0.16, 0.17), body);
    m.boxm(
        &(head * tr(vec3(0.0, 0.04, 0.172))),
        vec3(0.135, 0.04, 0.006),
        glow(accent, 3.2),
    );
    // mouth: an LED bar that opens with the vocal
    m.boxm(
        &(head * tr(vec3(0.0, -0.085, 0.172))),
        vec3(0.03 + 0.08 * p.mouth, 0.008 + 0.028 * p.mouth, 0.006),
        glow(accent, 1.0 + 4.0 * p.mouth),
    );
    for side in [-1.0f32, 1.0] {
        m.boxm(
            &(head * tr(vec3(0.18 * side, 0.0, 0.0))),
            vec3(0.02, 0.07, 0.07),
            joint,
        );
    }
    let tip = xf(&head, vec3(0.1, 0.34, -0.05));
    m.limb(xf(&head, vec3(0.1, 0.16, -0.05)), tip, 0.008, joint);
    m.sphere(tip, 0.025, glow(accent, 1.0 + 5.0 * p.beat));

    let mut hands = [vec3(0.0, 0.0, 0.0); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (hand, foot) = if side < 0.0 {
            (p.hand_r, p.foot_r)
        } else {
            (p.hand_l, p.foot_l)
        };
        // arm: elbows hang down, out and slightly back
        let shoulder = xf(&torso, vec3(0.31 * side, 0.55, 0.0));
        let pole = xf(base, vec3(0.9 * side, p.hip_y - 0.2, -0.5));
        let (elbow, wrist) = ik(shoulder, xf(base, hand), pole, UPPER_ARM, FOREARM);
        m.sphere(shoulder, 0.085, joint);
        m.limb(shoulder, elbow, 0.05, body);
        m.sphere(elbow, 0.058, joint);
        m.limb(elbow, wrist, 0.043, body);
        m.sphere(wrist, 0.062, lit(DARK, 0.7, 0.4));
        hands[k] = wrist;
        // leg: knees point forward
        let hip = xf(&torso, vec3(0.13 * side, -0.04, 0.0));
        let ankle = xf(base, foot + vec3(0.0, 0.07, 0.0));
        let knee_pole = xf(base, vec3(foot.x, p.hip_y * 0.5, foot.z + 1.5));
        let (knee, _) = ik(hip, ankle, knee_pole, THIGH, SHIN);
        m.limb(hip, knee, 0.068, body);
        m.sphere(knee, 0.072, joint);
        m.limb(knee, ankle, 0.056, body);
        m.boxm(
            &(base * tr(foot + vec3(0.0, 0.035, 0.06))),
            vec3(0.07, 0.035, 0.14),
            joint,
        );
    }
    (hands[0], hands[1])
}

/// Guitar or bass slung across the body. Returns `(strum point, neck start, neck end)` in the
/// robot's frame for the hand targets.
fn axe(
    m: &mut Mesh,
    base: &M4,
    hip_y: f32,
    sway: f32,
    neck_len: f32,
    color: [f32; 3],
    ring: f32,
) -> (V3, V3, V3) {
    let centre = vec3(-0.1 + sway, hip_y + 0.2, 0.2);
    let along = vec3(0.86, 0.48, 0.06).normalize();
    let across = vec3(0.0, 0.0, 1.0).cross(along).normalize();
    let out = along.cross(across);
    let frame = base
        * M4::from_cols(
            along.extend(0.0),
            across.extend(0.0),
            out.extend(0.0),
            centre.extend(1.0),
        );
    let paint = lit(color, 0.55, 0.3);
    m.boxm(&frame, vec3(0.23, 0.16, 0.035), paint);
    m.boxm(
        &(frame * tr(vec3(-0.12, 0.13, 0.0))),
        vec3(0.11, 0.1, 0.035),
        paint,
    );
    m.boxm(
        &(frame * tr(vec3(-0.12, -0.13, 0.0))),
        vec3(0.11, 0.1, 0.035),
        paint,
    );
    m.boxm(
        &(frame * tr(vec3(-0.04, 0.0, 0.04))),
        vec3(0.05, 0.07, 0.008),
        lit(DARK, 0.9, 0.3),
    );
    let (n0, n1) = (centre + along * 0.2, centre + along * (0.2 + neck_len));
    m.limb(xf(base, n0), xf(base, n1), 0.024, lit(DARK, 0.4, 0.5));
    m.boxm(
        &(frame * tr(vec3(0.27 + neck_len, 0.0, 0.0))),
        vec3(0.07, 0.04, 0.02),
        paint,
    );
    // strings light up while a note rings
    let s0 = centre - along * 0.08 + out * 0.042;
    let s1 = n1 + out * 0.03;
    m.limb(xf(base, s0), xf(base, s1), 0.006, glow(color, 1.0 + 6.0 * ring));
    (centre + out * 0.09, n0 + out * 0.05, n1 + out * 0.05)
}

// ─── Drum kit ──────────────────────────────────────────────────────────────

// Striking points in the drummer's frame (facing +Z, left hand on +X).
const SNARE_AT: V3 = vec3(-0.34, 0.84, 0.44);
const HAT_AT: V3 = vec3(0.62, 1.0, 0.4);
const TOM_HI_AT: V3 = vec3(-0.22, 1.07, 0.76);
const TOM_MID_AT: V3 = vec3(0.22, 1.07, 0.76);
const TOM_LO_AT: V3 = vec3(-0.74, 0.76, 0.26);
const CRASH_AT: V3 = vec3(0.8, 1.5, 0.7);
const RIDE_AT: V3 = vec3(-0.84, 1.42, 0.66);
const KICK_AT: V3 = vec3(0.0, 0.37, 0.98);

fn strike_point(d: Drum) -> V3 {
    match d {
        Drum::Snare => SNARE_AT,
        Drum::Hat | Drum::OpenHat => HAT_AT,
        Drum::TomHi => TOM_HI_AT,
        Drum::TomMid => TOM_MID_AT,
        Drum::TomLo => TOM_LO_AT,
        Drum::Crash => CRASH_AT,
        Drum::Kick => KICK_AT,
    }
}

/// Where a stick tip is at `t`: it travels between consecutive hits, lifting in between and
/// arriving exactly on the hit time.
fn stick_tip(hits: &[(f32, V3)], t: f32, rest: V3) -> V3 {
    let n = hits.partition_point(|h| h.0 <= t);
    let prev = n.checked_sub(1).map(|i| hits[i]).filter(|h| t - h.0 < 0.7);
    let next = hits.get(n).copied().filter(|h| h.0 - t < 0.7);
    let (ta, pa) = prev.unwrap_or_else(|| (next.map_or(t, |h| h.0 - 0.45), rest));
    let (tb, pb) = next.unwrap_or((ta + 0.45, rest));
    let gap = (tb - ta).max(1e-3);
    let u = ((t - ta) / gap).clamp(0.0, 1.0);
    let lift = (gap * 0.9).clamp(0.05, 0.32);
    lerp(pa, pb, smooth(u)) + vec3(0.0, lift * (PI * u).sin().powf(0.7), 0.0)
}

fn drum_kit(m: &mut Mesh, base: &M4, score: &Score, t: f32) {
    let shell = lit([0.5, 0.06, 0.1], 0.6, 0.3);
    let head = lit([0.85, 0.85, 0.82], 0.0, 0.7);
    let hardware = lit(CHROME, 0.9, 0.25);
    let brass = lit([0.95, 0.72, 0.28], 0.95, 0.28);
    let kick = pulse(score.drum_age(Drum::Kick, t), 9.0);

    // kick drum lies on its side; the front head flashes on every hit
    let kick_frame = base * tr(KICK_AT) * M4::from_angle_x(Rad(PI / 2.0));
    m.cyl(&kick_frame, 0.37, 0.21, 20, shell, glow(AMBER, 0.5 + 5.0 * kick));

    let mut drum = |at: V3, r: f32, depth: f32, which: Drum| {
        let hit = pulse(score.drum_age(which, t), 14.0);
        let frame = base * tr(at - vec3(0.0, depth + 0.012 * hit, 0.0));
        m.cyl(&frame, r, depth, 16, shell, head);
        let rim = base * tr(at + vec3(0.0, 0.004, 0.0));
        m.cyl(&rim, r + 0.012, 0.012, 16, glow(MAGENTA, 0.6 + 5.0 * hit), head);
    };
    drum(SNARE_AT, 0.19, 0.07, Drum::Snare);
    drum(TOM_HI_AT, 0.15, 0.1, Drum::TomHi);
    drum(TOM_MID_AT, 0.17, 0.11, Drum::TomMid);
    drum(TOM_LO_AT, 0.22, 0.2, Drum::TomLo);

    let mut cymbal = |at: V3, r: f32, age: Option<f32>, floor_x: f32| {
        let a = age.unwrap_or(9.0);
        let wobble = 0.3 * (-a * 4.0).exp() * (a * 26.0).sin();
        let frame =
            base * tr(at) * M4::from_angle_x(Rad(wobble + 0.12)) * M4::from_angle_z(Rad(wobble * 0.6));
        m.cyl(&frame, r, 0.006, 18, brass, brass);
        m.limb(
            xf(base, vec3(floor_x, 0.0, at.z + 0.1)),
            xf(base, at),
            0.012,
            hardware,
        );
    };
    cymbal(CRASH_AT, 0.27, score.drum_age(Drum::Crash, t), 0.95);
    cymbal(RIDE_AT, 0.29, None, -1.0);
    let hat_age = [Drum::Hat, Drum::OpenHat]
        .iter()
        .filter_map(|d| score.drum_age(*d, t))
        .fold(None, |best: Option<f32>, a| Some(best.map_or(a, |b| b.min(a))));
    let open = pulse(score.drum_age(Drum::OpenHat, t), 5.0);
    cymbal(
        HAT_AT + vec3(0.0, 0.03 * open, 0.0),
        0.18,
        hat_age.map(|a| a * 2.0),
        0.62,
    );
    m.cyl(
        &(base * tr(HAT_AT - vec3(0.0, 0.02, 0.0))),
        0.18,
        0.006,
        18,
        brass,
        brass,
    );

    m.cyl(
        &(base * tr(vec3(0.0, 0.3, 0.0))),
        0.2,
        0.3,
        12,
        hardware,
        lit(DARK, 0.2, 0.8),
    );
    for (a, b) in [(SNARE_AT, -0.34), (TOM_LO_AT, -0.74)] {
        m.limb(
            xf(base, vec3(b, 0.0, a.z)),
            xf(base, a - vec3(0.0, 0.15, 0.0)),
            0.012,
            hardware,
        );
    }
}

// ─── Camera ────────────────────────────────────────────────────────────────

/// `(first bar, last bar, position from, position to, target from, target to)`
type Shot = (f32, f32, [f32; 3], [f32; 3], [f32; 3], [f32; 3]);

const SINGER: [f32; 3] = [0.0, 1.62, 0.9];
const DRUMS: [f32; 3] = [0.0, 1.35, -3.0];
const GUITAR: [f32; 3] = [3.0, 1.4, -0.4];
const GUITAR_SOLO: [f32; 3] = [3.0, 1.4, 1.2];
const BASS: [f32; 3] = [-3.0, 1.4, -0.4];
const BAND: [f32; 3] = [0.0, 1.5, -1.0];
const BAND_HIGH: [f32; 3] = [0.0, 2.4, -2.0];
const HOLE: [f32; 3] = [0.0, 10.0, -28.0];

const SHOTS: &[Shot] = &[
    (
        0.0,
        2.0,
        [0.0, 7.0, 15.0],
        [0.0, 2.4, 11.5],
        HOLE,
        [0.0, 2.5, -2.0],
    ),
    (
        2.0,
        4.0,
        [0.0, 2.4, 11.5],
        [0.0, 2.0, 8.5],
        [0.0, 2.5, -2.0],
        [0.0, 1.6, -1.0],
    ),
    (4.0, 6.0, [-1.8, 1.7, 4.4], [-0.7, 1.7, 3.8], SINGER, SINGER),
    (6.0, 8.0, [-4.4, 1.3, 3.2], [-3.7, 1.4, 2.6], BASS, BASS),
    (
        8.0,
        10.0,
        [5.8, 0.6, 5.4],
        [4.6, 0.7, 4.8],
        [0.0, 1.8, -1.5],
        [0.0, 1.8, -1.5],
    ),
    (10.0, 12.0, [1.0, 1.7, 3.1], [0.5, 1.7, 2.8], SINGER, SINGER),
    (12.0, 15.0, [-1.8, 2.9, -0.3], [1.8, 2.7, -0.5], DRUMS, DRUMS),
    (
        15.0,
        16.0,
        [0.0, 2.6, -1.2],
        [0.0, 2.3, -1.5],
        [0.0, 1.2, -3.0],
        [0.0, 1.2, -3.0],
    ),
    (
        16.0,
        20.0,
        [-7.5, 3.0, 8.5],
        [7.5, 3.6, 8.5],
        BAND_HIGH,
        BAND_HIGH,
    ),
    (20.0, 22.0, [4.9, 0.7, 2.4], [4.0, 0.8, 2.0], GUITAR, GUITAR),
    (
        22.0,
        24.0,
        [0.0, 1.0, 3.8],
        [0.0, 1.2, 3.2],
        [0.0, 1.9, 0.5],
        [0.0, 1.9, 0.5],
    ),
    (
        24.0,
        26.0,
        [-1.0, 2.8, -6.4],
        [1.0, 2.6, -6.0],
        [0.0, 1.0, 3.0],
        [0.0, 1.0, 3.0],
    ),
    (26.0, 28.0, [2.8, 1.7, 1.6], [2.3, 1.7, 2.1], SINGER, SINGER),
    (28.0, 30.0, [-4.2, 1.0, 2.2], [-3.0, 1.2, 2.4], BASS, BASS),
    (30.0, 32.0, [-3.5, 1.6, 7.5], [-1.2, 1.6, 6.5], BAND, BAND),
    (32.0, 34.0, [2.9, 1.9, -2.0], [2.3, 2.1, -1.4], DRUMS, DRUMS),
    (34.0, 36.0, [0.0, 1.2, 5.5], [0.0, 3.6, 7.5], BAND, BAND),
    (
        36.0,
        40.0,
        [8.0, 2.6, 7.5],
        [-6.5, 4.2, 8.5],
        BAND_HIGH,
        BAND_HIGH,
    ),
    (40.0, 42.0, [0.0, 2.1, -0.7], [0.0, 2.3, -1.0], DRUMS, DRUMS),
    (42.0, 44.0, [0.0, 0.5, 6.8], [0.0, 0.6, 5.8], BAND_HIGH, BAND_HIGH),
    (
        44.0,
        46.0,
        [5.0, 0.8, 3.8],
        [3.9, 1.0, 3.4],
        GUITAR_SOLO,
        GUITAR_SOLO,
    ),
    (
        46.0,
        48.0,
        [1.5, 1.7, 3.0],
        [2.2, 1.5, 3.3],
        GUITAR_SOLO,
        GUITAR_SOLO,
    ),
    (48.0, 50.0, [0.0, 1.6, 3.5], [0.0, 1.7, 3.0], SINGER, SINGER),
    (
        50.0,
        52.0,
        [0.0, 3.0, 12.0],
        [0.0, 8.0, 17.0],
        [0.0, 4.0, -10.0],
        HOLE,
    ),
    (52.0, 56.0, [-8.0, 2.0, 6.5], [8.0, 2.6, 6.5], BAND, BAND),
    (56.0, 56.5, [4.4, 1.2, 1.9], [4.2, 1.2, 1.8], GUITAR, GUITAR),
    (56.5, 57.0, [-4.4, 1.2, 1.9], [-4.2, 1.2, 1.8], BASS, BASS),
    (57.0, 57.5, [0.0, 2.3, -0.9], [0.0, 2.2, -1.1], DRUMS, DRUMS),
    (57.5, 58.0, [0.0, 1.6, 3.3], [0.0, 1.6, 3.0], SINGER, SINGER),
    (58.0, 60.0, [0.0, 2.2, 9.5], [0.0, 1.9, 7.0], BAND, BAND),
    (60.0, 62.0, [0.0, 1.9, 7.0], [0.0, 3.2, 9.5], BAND, BAND_HIGH),
    (62.0, 66.0, [0.0, 3.2, 9.5], [0.0, 7.5, 17.0], BAND_HIGH, HOLE),
];

/// Camera position and look-at target at song time `t`.
pub fn camera(t: f32) -> (V3, V3) {
    let bar = t / bar_sec();
    let shot = SHOTS
        .iter()
        .find(|s| bar >= s.0 && bar < s.1)
        .unwrap_or(&SHOTS[SHOTS.len() - 1]);
    let u = ((bar - shot.0) / (shot.1 - shot.0)).clamp(0.0, 1.0);
    // long moves ease in and out; short cuts drift linearly
    let e = if shot.1 - shot.0 >= 3.0 { smooth(u) } else { u };
    let pos = lerp(V3::from(shot.2), V3::from(shot.3), e);
    let target = lerp(V3::from(shot.4), V3::from(shot.5), e);
    // a little handheld life
    let shake = vec3(
        (t * 0.83).sin() * 0.025,
        (t * 1.31).sin() * 0.018,
        (t * 0.57).cos() * 0.02,
    );
    (pos + shake, target)
}

struct CamBasis {
    pos: V3,
    fwd: V3,
    right: V3,
    up: V3,
    half_w: f32,
    half_h: f32,
}

// ─── Stage ─────────────────────────────────────────────────────────────────

/// Values the shader needs each frame (see `shaders/ai_band_stage.wgsl`).
pub struct Signals {
    pub kick: f32,
    pub kick_age: f32,
    pub snare: f32,
    pub beat: f32,
    pub energy: f32,
    pub vocal: f32,
    pub fade: f32,
    pub guitarist: [f32; 2],
}

pub struct Stage {
    pub score: Score,
    sticks_left: Vec<(f32, V3)>,
    sticks_right: Vec<(f32, V3)>,
}

const SINGER_Z: f32 = 0.9;
const BASSIST_AT: [f32; 2] = [-3.0, -0.4];
const DRUMMER_AT: V3 = vec3(0.0, 0.4, -3.2);

impl Stage {
    pub fn new(score: Score) -> Self {
        let hand = |h: Hand| -> Vec<(f32, V3)> {
            score
                .drums
                .iter()
                .filter(|d| d.hand == h)
                .map(|d| (d.t, strike_point(d.drum)))
                .collect()
        };
        Self {
            sticks_left: hand(Hand::Left),
            sticks_right: hand(Hand::Right),
            score,
        }
    }

    /// Guitarist's stage position: walks to the front for the solo.
    fn guitarist_z(t: f32) -> f32 {
        let bar = t / bar_sec();
        let forward = smooth((bar - 43.4) / 0.9) - smooth((bar - 48.0) / 0.9);
        -0.4 + 1.6 * forward
    }

    pub fn signals(&self, t: f32) -> Signals {
        let kick_age = self.score.drum_age(Drum::Kick, t).unwrap_or(9.0);
        let (sec, _, _) = section_at(t);
        let total = song_sec();
        Signals {
            kick: (-kick_age * 7.0).exp(),
            kick_age,
            snare: pulse(self.score.drum_age(Drum::Snare, t), 9.0),
            beat: (t / beat_sec()).fract(),
            energy: energy(sec),
            vocal: self.score.vocal_level(t),
            fade: smooth(t / 1.5) * smooth((total - t) / 2.2),
            guitarist: [3.0, Self::guitarist_z(t)],
        }
    }

    /// Build the whole frame for song time `t`.
    pub fn build(&self, t: f32, aspect: f32) -> (Vec<GameVertex>, Vec<u32>) {
        let mut m = Mesh::default();
        let sig = self.signals(t);
        let (cam_pos, cam_target) = camera(t);
        let fwd = (cam_target - cam_pos).normalize();
        let right = fwd.cross(vec3(0.0, 1.0, 0.0)).normalize();
        let cam = CamBasis {
            pos: cam_pos,
            fwd,
            right,
            up: right.cross(fwd),
            half_h: 35f32.to_radians().tan(),
            half_w: 35f32.to_radians().tan() * aspect,
        };

        // sky dome and floor: the shader paints the black hole and the warped grid
        let sky = Mat {
            c: [0.0; 3],
            metal: 0.0,
            rough: 1.0,
            emis: 0.0,
            id: SKY,
        };
        m.sphere(cam.pos, 300.0, sky);
        let f = 300.0;
        m.quad(
            [
                vec3(-f, 0.0, -f),
                vec3(f, 0.0, -f),
                vec3(f, 0.0, f),
                vec3(-f, 0.0, f),
            ],
            vec3(0.0, 1.0, 0.0),
            Mat { id: FLOOR, ..sky },
        );

        self.dressing(&mut m, t, &sig);
        self.drummer(&mut m, t, &sig);
        self.singer(&mut m, t, &sig);
        self.string_player(&mut m, t, &sig, true);
        self.string_player(&mut m, t, &sig, false);
        self.beams(&mut m, t, &sig, &cam);
        self.titles(&mut m, t, &cam);
        (m.v, m.i)
    }

    /// Riser, amp stacks, light truss and the portal ring behind the drums.
    fn dressing(&self, m: &mut Mesh, t: f32, sig: &Signals) {
        let id = M4::from_scale(1.0);
        let black = lit(DARK, 0.2, 0.85);
        m.boxm(&tr(vec3(0.0, 0.2, -3.2)), vec3(1.9, 0.2, 1.5), black);
        m.boxm(
            &tr(vec3(0.0, 0.39, -1.69)),
            vec3(1.9, 0.012, 0.012),
            glow(CYAN, 1.5 + 4.0 * sig.kick),
        );

        let bass_ring = self.note_ring(&self.score.bass, t, 6.0);
        for side in [-1.0f32, 1.0] {
            let x = 4.9 * side;
            m.boxm(&tr(vec3(x, 0.85, -2.3)), vec3(0.55, 0.85, 0.35), black);
            for (row, y) in [0.45f32, 1.25].into_iter().enumerate() {
                let cone = tr(vec3(x, y, -1.94)) * M4::from_angle_x(Rad(PI / 2.0));
                let colour = if side < 0.0 { VIOLET } else { MAGENTA };
                let level = if side < 0.0 { bass_ring } else { sig.snare };
                m.cyl(
                    &cone,
                    0.3 + 0.02 * level,
                    0.01,
                    16,
                    black,
                    glow(colour.map(|c| c * 0.12), 0.5 + (4.0 - 1.5 * row as f32) * level),
                );
            }
        }

        // portal ring: lights chase around it in time with the bar
        let centre = vec3(0.0, 2.9, -5.6);
        let segments = 36;
        let chase = (t / bar_sec()).fract();
        for k in 0..segments {
            let u = k as f32 / segments as f32;
            let a = TAU * u;
            let p = centre + vec3(a.cos(), a.sin(), 0.0) * 3.0;
            let frame = tr(p) * M4::from_angle_z(Rad(a));
            let head = ((u - chase).rem_euclid(1.0) * 4.0).fract();
            let colour = if k % 2 == 0 { CYAN } else { MAGENTA };
            m.boxm(
                &frame,
                vec3(0.07, 0.24, 0.07),
                glow(
                    colour,
                    0.5 + 5.0 * sig.energy * (1.0 - head).powi(3) + 2.0 * sig.kick,
                ),
            );
        }

        // truss
        let truss = lit([0.12, 0.12, 0.14], 0.8, 0.4);
        m.boxm(&(id * tr(vec3(0.0, 6.2, -1.6))), vec3(6.4, 0.07, 0.07), truss);
        for side in [-1.0f32, 1.0] {
            m.limb(
                vec3(6.4 * side, 0.0, -1.6),
                vec3(6.4 * side, 6.2, -1.6),
                0.07,
                truss,
            );
        }
    }

    /// 0..1 while the latest note of `notes` is still ringing.
    fn note_ring(&self, notes: &[Note], t: f32, rate: f32) -> f32 {
        pulse(last_at(notes, t, |n| n.t).map(|i| t - notes[i].t), rate)
    }

    fn drummer(&self, m: &mut Mesh, t: f32, sig: &Signals) {
        let base = tr(DRUMMER_AT);
        drum_kit(m, &base, &self.score, t);
        let tips = [
            stick_tip(&self.sticks_right, t, SNARE_AT + vec3(0.0, 0.14, 0.0)),
            stick_tip(&self.sticks_left, t, HAT_AT + vec3(0.0, 0.14, 0.0)),
        ];
        let hip_y = 0.66;
        let shoulders = [vec3(-0.31, hip_y + 0.55, 0.0), vec3(0.31, hip_y + 0.55, 0.0)];
        // the hand holds the stick about 36 cm behind its tip, on the way back to the shoulder
        let grip = |tip: V3, shoulder: V3| tip + (shoulder + vec3(0.0, 0.2, 0.25) - tip).normalize() * 0.36;
        let hands = [grip(tips[0], shoulders[0]), grip(tips[1], shoulders[1])];
        let pose = Pose {
            hip_y,
            sway: 0.0,
            lean: 0.1 + 0.05 * sig.kick,
            head_pitch: 0.2 * sig.kick * sig.energy,
            head_yaw: 0.12 * (t * 0.9).sin(),
            hand_r: hands[0],
            hand_l: hands[1],
            foot_r: vec3(-0.22, 0.03 + 0.05 * (1.0 - sig.kick).powi(4).min(1.0) * 0.4, 0.55),
            foot_l: vec3(0.5, 0.03, 0.5),
            mouth: 0.0,
            beat: sig.kick,
        };
        let (wrist_r, wrist_l) = robot(m, &base, &pose, [0.75, 0.62, 0.4], AMBER);
        let stick = lit([0.9, 0.85, 0.7], 0.0, 0.6);
        for (wrist, tip) in [(wrist_r, tips[0]), (wrist_l, tips[1])] {
            let tip = xf(&base, tip);
            m.limb(wrist + (wrist - tip).normalize() * 0.08, tip, 0.011, stick);
        }
    }

    fn singer(&self, m: &mut Mesh, t: f32, sig: &Signals) {
        let base = tr(vec3(0.0, 0.0, SINGER_Z));
        let score = &self.score;
        let sway = 0.05 * (t * PI / beat_sec() * 0.5).sin() * sig.energy;
        let hip_y = 0.955 - 0.025 * sig.kick * sig.energy;

        // keyboard on an X-stand, tilted so its keys face the audience
        let board = tr(vec3(0.0, 1.07, 0.46)) * M4::from_angle_x(Rad(0.3));
        let wb = base * board;
        m.boxm(&wb, vec3(0.62, 0.035, 0.17), lit(DARK, 0.5, 0.4));
        m.boxm(
            &(wb * tr(vec3(0.0, 0.037, 0.03))),
            vec3(0.58, 0.004, 0.11),
            glow([0.16, 0.17, 0.2], 0.4),
        );
        for side in [-1.0f32, 1.0] {
            m.limb(
                xf(&base, vec3(0.45 * side, 0.0, 0.46)),
                xf(&base, vec3(-0.35 * side, 1.05, 0.46)),
                0.016,
                lit(CHROME, 0.9, 0.3),
            );
        }
        let key = |x: f32, press: f32| xf(&board, vec3(x, 0.09 - press, -0.02));

        // right hand plays the arpeggio (or holds the mic stand when there is none)
        let arp = last_at(&score.arp, t, |n| n.t).map(|i| (score.arp[i], t - score.arp[i].t));
        let mic = vec3(-0.02, 1.65, 0.27);
        let hand_r = match arp {
            Some((n, age)) if age < 0.6 => {
                let x = -0.1 - ((n.midi - 64) as f32 / 26.0).clamp(0.0, 1.0) * 0.4;
                m.boxm(
                    &(wb * tr(vec3(x, 0.045, 0.03))),
                    vec3(0.022, 0.005, 0.1),
                    glow(CYAN, 6.0 * (-age * 10.0).exp()),
                );
                key(x, 0.04 * (-age * 16.0).exp())
            }
            _ => vec3(-0.16, 1.36, 0.24),
        };
        // left hand holds the pad chord and digs in on each change
        let pad = last_at(&score.pad, t, |c| c.t).map(|i| (score.pad[i], t - score.pad[i].t));
        let hand_l = match pad {
            Some((c, age)) => {
                let x = 0.16 + ((c.midis[0] - 52) as f32 / 10.0).clamp(0.0, 1.0) * 0.3;
                m.boxm(
                    &(wb * tr(vec3(x, 0.045, 0.03))),
                    vec3(0.06, 0.005, 0.1),
                    glow(MAGENTA, 0.6 + 3.0 * (-age * 3.0).exp()),
                );
                key(x, 0.035 * (-age * 8.0).exp())
            }
            None => key(0.25, 0.0),
        };

        m.limb(
            xf(&base, vec3(-0.3, 0.0, 0.2)),
            xf(&base, mic),
            0.012,
            lit(CHROME, 0.9, 0.3),
        );
        m.sphere(xf(&base, mic), 0.045, lit([0.2, 0.2, 0.22], 0.7, 0.5));

        let pose = Pose {
            hip_y,
            sway,
            lean: 0.1,
            head_pitch: -0.16 * sig.vocal + 0.08 * sig.kick * sig.energy,
            head_yaw: 0.22 * (t * 0.45).sin(),
            hand_r,
            hand_l,
            foot_r: vec3(-0.17, 0.0, 0.0),
            foot_l: vec3(0.17, 0.0, 0.02),
            mouth: sig.vocal,
            beat: sig.kick,
        };
        robot(m, &base, &pose, CHROME, CYAN);
    }

    /// Guitarist (stage left of the singer, +X) or bassist (-X).
    fn string_player(&self, m: &mut Mesh, t: f32, sig: &Signals, guitarist: bool) {
        let score = &self.score;
        let (x, z, yaw, accent, shell) = if guitarist {
            (3.0, Self::guitarist_z(t), -0.3, MAGENTA, [0.85, 0.8, 0.84])
        } else {
            (BASSIST_AT[0], BASSIST_AT[1], 0.3, VIOLET, [0.62, 0.64, 0.78])
        };
        let base = tr(vec3(x, 0.0, z)) * M4::from_angle_y(Rad(yaw));

        // (age of the latest note, its fret position 0..1, its index) for this instrument
        let lead = last_at(&score.lead, t, |n| n.t)
            .map(|i| (i, score.lead[i]))
            .filter(|(_, n)| t < n.t + n.dur + 0.3);
        let (age, fret, index) = if guitarist {
            if let Some((i, n)) = lead {
                (t - n.t, 0.45 + (n.midi - 69) as f32 / 17.0 * 0.5, i)
            } else if let Some(i) = last_at(&score.guitar, t, |g| g.t) {
                let g = score.guitar[i];
                let fret = match g.kind {
                    GuitarKind::Clean => 0.3 + (g.midi - 52) as f32 / 30.0 * 0.4,
                    _ => 0.12 + (g.midi - 40) as f32 / 10.0 * 0.3,
                };
                (t - g.t, fret, i)
            } else {
                (9.0, 0.2, 0)
            }
        } else if let Some(i) = last_at(&score.bass, t, |n| n.t) {
            let n = score.bass[i];
            (t - n.t, 0.15 + (n.midi - 28) as f32 / 22.0 * 0.6, i)
        } else {
            (9.0, 0.2, 0)
        };
        let soloing = guitarist && lead.is_some();
        let ring = (-age * if guitarist { 3.0 } else { 6.0 }).exp();

        let sway = 0.06 * (t * PI / beat_sec()).sin() * sig.energy * if guitarist { 1.0 } else { -1.0 };
        let dip = 0.03 * sig.kick * sig.energy + if soloing { 0.06 } else { 0.0 };
        let hip_y = 0.955 - dip;
        let (strum_at, neck0, neck1) = axe(
            m,
            &base,
            hip_y,
            sway,
            if guitarist { 0.78 } else { 0.95 },
            accent,
            ring,
        );
        // strumming hand alternates down and up strokes; the bassist plucks more gently
        let stroke = (PI * (age / 0.11).min(1.0)).cos() * if index % 2 == 0 { 1.0 } else { -1.0 };
        let hand_r = strum_at + vec3(0.0, stroke * if guitarist { 0.075 } else { 0.035 }, 0.0);
        let hand_l = lerp(neck0, neck1, fret.clamp(0.05, 0.98));

        // head-bang in the loud sections, lean back into the solo
        let bang = (TAU * sig.beat).cos().max(0.0).powi(2) * 0.38 * (sig.energy - 0.5).max(0.0) * 2.0;
        let pose = Pose {
            hip_y,
            sway,
            lean: if soloing { -0.2 } else { 0.06 },
            head_pitch: if soloing { -0.25 } else { bang },
            head_yaw: if guitarist { -0.2 } else { 0.2 } + 0.15 * (t * 0.6).sin(),
            hand_r,
            hand_l,
            foot_r: vec3(-0.2, 0.0, if soloing { 0.25 } else { 0.0 }),
            foot_l: vec3(0.2, 0.0, 0.03),
            mouth: 0.0,
            beat: ring,
        };
        robot(m, &base, &pose, shell, accent);
    }

    /// Six moving light beams, drawn as camera-facing translucent wedges.
    fn beams(&self, m: &mut Mesh, t: f32, sig: &Signals, cam: &CamBasis) {
        let mut beams: Vec<(f32, V3, V3, [f32; 3], f32)> = (0..6)
            .map(|k| {
                let kf = k as f32;
                let lamp = vec3(-5.5 + 2.2 * kf, 6.1, -1.6);
                let aim = vec3(
                    lamp.x * 0.7 + (t * 0.7 + kf * 1.9).sin() * 2.6,
                    0.0,
                    1.0 + (t * 0.5 + kf * 1.3).cos() * 2.4,
                );
                let colour = [MAGENTA, CYAN, AMBER][k % 3];
                // lights flash on the beat and open up in the loud sections
                let flash = 0.35 + 0.65 * (1.0 - sig.beat).powi(2);
                let level =
                    sig.fade * sig.energy * flash * if k % 2 == 0 { 1.0 } else { 0.4 + 0.6 * sig.snare };
                ((lamp - cam.pos).magnitude2(), lamp, aim, colour, level)
            })
            .collect();
        beams.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, lamp, aim, colour, level) in beams {
            m.sphere(lamp, 0.12, glow(colour, 2.0 + 6.0 * level));
            let axis = aim - lamp;
            let side = axis.cross(cam.pos - lamp).normalize();
            let mat = Mat {
                c: colour,
                metal: 0.0,
                rough: 1.0,
                emis: level,
                id: BEAM,
            };
            let (w0, w1) = (0.07, 1.25);
            let b = m.v.len() as u32;
            m.vert(lamp - side * w0, cam.fwd, [-1.0, 0.0], mat);
            m.vert(lamp + side * w0, cam.fwd, [1.0, 0.0], mat);
            m.vert(aim + side * w1, cam.fwd, [1.0, 1.0], mat);
            m.vert(aim - side * w1, cam.fwd, [-1.0, 1.0], mat);
            m.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }

    /// Pixel text one metre in front of the lens. `(cx, cy)` is the centre in -1..1 screen
    /// units, `px` the pixel size; `style(char index)` gives colour and opacity.
    fn text(
        m: &mut Mesh,
        cam: &CamBasis,
        s: &str,
        cx: f32,
        cy: f32,
        px: f32,
        style: impl Fn(usize) -> ([f32; 3], f32),
    ) {
        let n = s.chars().count();
        let width = (n as f32 * 6.0 - 1.0) * px;
        let x0 = cx * cam.half_w - width * 0.5;
        let y0 = cy * cam.half_h + 3.5 * px;
        // shadow pass first (slightly further away), then the glyphs
        for (depth, dx, shadow) in [(1.004f32, 0.35f32, true), (1.0, 0.0, false)] {
            let origin = cam.pos + cam.fwd * depth;
            for (i, ch) in s.chars().enumerate() {
                let (colour, alpha) = style(i);
                if alpha <= 0.01 {
                    continue;
                }
                let mat = Mat {
                    c: if shadow { [0.0; 3] } else { colour },
                    metal: 0.0,
                    rough: 1.0,
                    emis: alpha * if shadow { 0.75 } else { 1.0 },
                    id: TEXT,
                };
                for (row, bits) in font::glyph(ch).iter().enumerate() {
                    for col in 0..5 {
                        if bits & (0x10 >> col) == 0 {
                            continue;
                        }
                        let x = x0 + (i as f32 * 6.0 + col as f32 + dx) * px;
                        let y = y0 - (row as f32 + dx) * px;
                        let p = origin + cam.right * x + cam.up * y;
                        let (r, u) = (cam.right * px * 0.94, cam.up * px * 0.94);
                        m.quad([p - u, p + r - u, p + r, p], -cam.fwd, mat);
                    }
                }
            }
        }
    }

    /// Title card, karaoke lyrics and end card.
    fn titles(&self, m: &mut Mesh, t: f32, cam: &CamBasis) {
        let white = [1.0, 1.0, 1.0];
        let card = |from: f32, to: f32| smooth((t - from) / 1.2) * smooth((to - t) / 1.0);
        let fit = |s: &str, px: f32| px.min(2.0 * cam.half_w * 0.86 / (s.len() as f32 * 6.0));

        let a = card(1.0, 7.6);
        if a > 0.01 {
            let title = "PARALLEL LINES";
            Self::text(m, cam, title, 0.0, 0.16, fit(title, 0.021), |_| (white, a));
            Self::text(m, cam, "THE GEODESICS", 0.0, -0.06, 0.0095, |_| (CYAN, a));
        }
        let total = song_sec();
        let a = card(total - 9.0, total - 0.6);
        if a > 0.01 {
            Self::text(m, cam, "RENDERED AND SYNTHESIZED IN", 0.0, 0.12, 0.007, |_| {
                (CYAN, a)
            });
            Self::text(m, cam, "METATOPIA ENGINE", 0.0, -0.02, 0.014, |_| (white, a));
        }

        let score = &self.score;
        let Some(line) = score.lines.iter().find(|l| t >= l.t0 - 0.35 && t < l.t1 + 0.45) else {
            return;
        };
        let shown = score.line_text(line);
        // which word each character belongs to (spaces belong to the word before them)
        let mut owner = Vec::with_capacity(shown.len());
        for (k, w) in score.words[line.first_word..line.first_word + line.n_words]
            .iter()
            .enumerate()
        {
            owner.extend(std::iter::repeat_n(line.first_word + k, w.text.len() + 1));
        }
        let alpha = smooth((t - (line.t0 - 0.35)) / 0.25) * smooth((line.t1 + 0.45 - t) / 0.3);
        let px = fit(&shown, 0.0082);
        Self::text(m, cam, &shown, 0.0, -0.8, px, |i| {
            let w = &score.words[owner[i.min(owner.len() - 1)]];
            if t >= w.t + w.dur {
                (white, alpha)
            } else if t >= w.t {
                (CYAN, alpha)
            } else {
                ([0.55, 0.5, 0.7], alpha * 0.8)
            }
        });
    }
}
