use super::math_utils::{rotate_xyz, rotate_y};
use super::mesh_primitives::{
    append_box, append_box_ex, append_capsule, append_cone, append_cylinder, append_sphere, append_torus_arc,
};
use super::types::{
    GizmoAxis, GizmoMode, MAT_BRUSHED, MAT_CIRCUIT, MAT_HEX_FLOOR, MAT_STANDARD, MAT_UNLIT, MAT_WATER,
    MeshKind, SceneObject3D, Vertex3D,
};
use cgmath::{InnerSpace, Vector3};
use std::f32::consts::{PI, TAU};

pub(crate) fn append_scene_object(out: &mut Vec<Vertex3D>, obj: &SceneObject3D, selected: bool, time: f32) {
    if !obj.alive {
        return;
    }
    let rot = obj.rotation_deg;
    let yaw = obj.rotation_deg.y.to_radians();
    let base_mat = [obj.metallic, obj.roughness, obj.emissive, MAT_STANDARD];
    let brushed_mat = [
        obj.metallic.max(0.78),
        obj.roughness.min(0.26),
        obj.emissive,
        MAT_BRUSHED,
    ];
    let circuit_mat = [0.25, 0.18, obj.emissive.max(1.2), MAT_CIRCUIT];

    match obj.kind {
        MeshKind::ArenaFloor => {
            let half = Vector3::new(32.0 * obj.scale.x, 0.25 * obj.scale.y, 32.0 * obj.scale.z);
            let floor_mat = [obj.metallic, obj.roughness, obj.emissive, MAT_HEX_FLOOR];
            append_box(out, obj.position, half, 0.0, obj.color, floor_mat);

            let rail_mat = [0.65, 0.20, 0.85, MAT_CIRCUIT];
            let rail_col = [0.10, 0.72, 1.0];
            append_box(
                out,
                Vector3::new(0.0, 0.18, -31.6),
                Vector3::new(31.6, 0.18, 0.22),
                0.0,
                rail_col,
                rail_mat,
            );
            append_box(
                out,
                Vector3::new(0.0, 0.18, 31.6),
                Vector3::new(31.6, 0.18, 0.22),
                0.0,
                rail_col,
                rail_mat,
            );
            append_box(
                out,
                Vector3::new(-31.6, 0.18, 0.0),
                Vector3::new(0.22, 0.18, 31.6),
                0.0,
                rail_col,
                rail_mat,
            );
            append_box(
                out,
                Vector3::new(31.6, 0.18, 0.0),
                Vector3::new(0.22, 0.18, 31.6),
                0.0,
                rail_col,
                rail_mat,
            );
        }
        MeshKind::WaterPool => {
            let w_half = Vector3::new(5.4 * obj.scale.x, 0.05 * obj.scale.y, 5.4 * obj.scale.z);
            let water_mat = [0.15, 0.05, 0.08, MAT_WATER];
            append_box(out, obj.position, w_half, yaw, obj.color, water_mat);

            let curb_col = [0.22, 0.28, 0.36];
            let curb_mat = [0.85, 0.22, 0.05, MAT_BRUSHED];
            let sx = 5.55 * obj.scale.x;
            let sz = 5.55 * obj.scale.z;
            append_box(
                out,
                obj.position + Vector3::new(0.0, 0.09, -sz),
                Vector3::new(sx, 0.11, 0.18),
                0.0,
                curb_col,
                curb_mat,
            );
            append_box(
                out,
                obj.position + Vector3::new(0.0, 0.09, sz),
                Vector3::new(sx, 0.11, 0.18),
                0.0,
                curb_col,
                curb_mat,
            );
            append_box(
                out,
                obj.position + Vector3::new(-sx, 0.09, 0.0),
                Vector3::new(0.18, 0.11, sz),
                0.0,
                curb_col,
                curb_mat,
            );
            append_box(
                out,
                obj.position + Vector3::new(sx, 0.09, 0.0),
                Vector3::new(0.18, 0.11, sz),
                0.0,
                curb_col,
                curb_mat,
            );
        }
        MeshKind::SuspensionBridge => {
            let p = obj.position;
            let s = obj.scale;
            let deck_half = Vector3::new(5.6 * s.x, 0.16 * s.y, 1.55 * s.z);
            append_box_ex(out, p, deck_half, rot, obj.color, brushed_mat);

            let strip_col = [0.12, 0.88, 1.0];
            for z_side in [-1.32_f32, 1.32_f32] {
                let offset = rotate_xyz(Vector3::new(0.0, 0.18 * s.y, z_side * s.z), rot);
                append_box_ex(
                    out,
                    p + offset,
                    Vector3::new(5.5 * s.x, 0.04 * s.y, 0.08 * s.z),
                    rot,
                    strip_col,
                    circuit_mat,
                );
            }

            let pylon_col = [0.28, 0.34, 0.44];
            for x_side in [-3.8_f32, 3.8_f32] {
                for z_side in [-1.45_f32, 1.45_f32] {
                    let local = Vector3::new(x_side * s.x, 0.45 * s.y, z_side * s.z);
                    append_box_ex(
                        out,
                        p + rotate_xyz(local, rot),
                        Vector3::new(0.22 * s.x, 1.65 * s.y, 0.22 * s.z),
                        rot,
                        pylon_col,
                        brushed_mat,
                    );
                }
                let beam_local = Vector3::new(x_side * s.x, 2.02 * s.y, 0.0);
                append_box_ex(
                    out,
                    p + rotate_xyz(beam_local, rot),
                    Vector3::new(0.20 * s.x, 0.14 * s.y, 1.62 * s.z),
                    rot,
                    pylon_col,
                    brushed_mat,
                );
            }

            for (x_end, tilt) in [(-6.35_f32, 16.0_f32), (6.35_f32, -16.0_f32)] {
                let ramp_local = Vector3::new(x_end * s.x, -0.34 * s.y, 0.0);
                let ramp_rot = Vector3::new(rot.x, rot.y, rot.z + tilt);
                append_box_ex(
                    out,
                    p + rotate_xyz(ramp_local, rot),
                    Vector3::new(1.15 * s.x, 0.12 * s.y, 1.45 * s.z),
                    ramp_rot,
                    obj.color,
                    brushed_mat,
                );
            }
        }
        MeshKind::SciFiArchway => {
            let p = obj.position;
            let s = obj.scale;
            for x_side in [-2.65_f32, 2.65_f32] {
                let col_local = Vector3::new(x_side * s.x, 1.85 * s.y, 0.0);
                append_box_ex(
                    out,
                    p + rotate_xyz(col_local, rot),
                    Vector3::new(0.42 * s.x, 1.85 * s.y, 0.52 * s.z),
                    rot,
                    obj.color,
                    brushed_mat,
                );
                let trim_local = Vector3::new((x_side - x_side.signum() * 0.44) * s.x, 1.85 * s.y, 0.0);
                append_box_ex(
                    out,
                    p + rotate_xyz(trim_local, rot),
                    Vector3::new(0.06 * s.x, 1.75 * s.y, 0.25 * s.z),
                    rot,
                    [0.12, 0.88, 1.0],
                    circuit_mat,
                );
            }
            let arch_center = p + rotate_xyz(Vector3::new(0.0, 3.65 * s.y, 0.0), rot);
            let arch_rot = Vector3::new(rot.x + 90.0, rot.y, rot.z);
            append_torus_arc(
                out,
                arch_center,
                arch_rot,
                2.65 * s.x,
                0.36 * s.y,
                PI,
                24,
                14,
                obj.color,
                brushed_mat,
            );
            let keystone_pos = p + rotate_xyz(Vector3::new(0.0, 6.32 * s.y, 0.0), rot);
            append_box_ex(
                out,
                keystone_pos,
                Vector3::new(0.42 * s.x, 0.52 * s.y, 0.58 * s.z),
                rot,
                [0.15, 0.92, 1.0],
                [0.2, 0.12, 1.65, MAT_CIRCUIT],
            );
        }
        MeshKind::TurretTower => {
            let p = obj.position;
            let s = obj.scale;
            append_cylinder(
                out,
                p - Vector3::new(0.0, 1.45 * s.y, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
                0.78 * s.x,
                1.85 * s.y,
                6,
                obj.color,
                brushed_mat,
            );
            append_torus_arc(
                out,
                p + Vector3::new(0.0, 0.35 * s.y, 0.0),
                Vector3::new(0.0, time * 55.0, 0.0),
                0.68 * s.x,
                0.09 * s.y,
                TAU,
                20,
                10,
                [1.0, 0.28, 0.14],
                [0.3, 0.15, 1.55, MAT_CIRCUIT],
            );
            let head_pos = p + Vector3::new(0.0, 0.82 * s.y, 0.0);
            append_box_ex(
                out,
                head_pos,
                Vector3::new(0.56 * s.x, 0.38 * s.y, 0.68 * s.z),
                rot,
                [0.24, 0.28, 0.36],
                brushed_mat,
            );
            let fwd = rotate_y(Vector3::new(0.0, 0.0, 1.0), yaw);
            let right = rotate_y(Vector3::new(1.0, 0.0, 0.0), yaw);
            for side in [-0.28_f32, 0.28_f32] {
                let barrel_base = head_pos + right * (side * s.x) + fwd * (0.45 * s.z);
                append_cylinder(
                    out,
                    barrel_base,
                    fwd,
                    0.09 * s.x,
                    0.95 * s.z,
                    12,
                    [0.18, 0.22, 0.28],
                    brushed_mat,
                );
                let muzzle = barrel_base + fwd * (0.96 * s.z);
                append_sphere(
                    out,
                    muzzle,
                    Vector3::new(0.11 * s.x, 0.11 * s.y, 0.11 * s.z),
                    8,
                    10,
                    [1.0, 0.22, 0.12],
                    [0.1, 0.1, 2.2, MAT_CIRCUIT],
                );
            }
        }
        MeshKind::CyberPillar => {
            let p = obj.position;
            let s = obj.scale;
            append_cylinder(
                out,
                p - Vector3::new(0.0, 1.8 * s.y, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
                0.56 * s.x,
                3.6 * s.y,
                8,
                obj.color,
                brushed_mat,
            );
            for ring_y in [-0.95_f32, 0.0_f32, 0.95_f32] {
                append_torus_arc(
                    out,
                    p + Vector3::new(0.0, ring_y * s.y, 0.0),
                    Vector3::new(0.0, 0.0, 0.0),
                    0.58 * s.x,
                    0.065 * s.y,
                    TAU,
                    18,
                    10,
                    [0.12, 0.86, 1.0],
                    circuit_mat,
                );
            }
        }
        MeshKind::StepPlatform => {
            let half = Vector3::new(1.8 * obj.scale.x, 0.35 * obj.scale.y, 1.8 * obj.scale.z);
            append_box_ex(out, obj.position, half, rot, obj.color, brushed_mat);
            let trim_half = Vector3::new(1.83 * obj.scale.x, 0.05 * obj.scale.y, 1.83 * obj.scale.z);
            append_box_ex(
                out,
                obj.position + Vector3::new(0.0, half.y * 0.72, 0.0),
                trim_half,
                rot,
                [0.15, 0.85, 1.0],
                circuit_mat,
            );
        }
        MeshKind::JumpPad => {
            let base = obj.position - Vector3::new(0.0, 0.18 * obj.scale.y, 0.0);
            append_cylinder(
                out,
                base,
                Vector3::new(0.0, 1.0, 0.0),
                0.95 * obj.scale.x,
                0.24 * obj.scale.y,
                20,
                [0.18, 0.22, 0.30],
                brushed_mat,
            );
            append_torus_arc(
                out,
                obj.position + Vector3::new(0.0, 0.08 * obj.scale.y, 0.0),
                Vector3::new(0.0, time * 90.0, 0.0),
                0.72 * obj.scale.x,
                0.09 * obj.scale.y,
                TAU,
                22,
                12,
                obj.color,
                [0.2, 0.1, 2.2, MAT_CIRCUIT],
            );
        }
        MeshKind::EnergyCore => {
            let p = obj.position;
            let s = obj.scale;
            append_sphere(
                out,
                p,
                Vector3::new(0.62 * s.x, 0.62 * s.y, 0.62 * s.z),
                16,
                24,
                obj.color,
                [0.2, 0.12, obj.emissive.max(1.5), MAT_CIRCUIT],
            );
            append_torus_arc(
                out,
                p,
                Vector3::new(35.0, time * 65.0, 20.0),
                0.88 * s.x,
                0.065 * s.y,
                TAU,
                24,
                12,
                [0.22, 0.94, 1.0],
                [0.85, 0.15, 1.6, MAT_CIRCUIT],
            );
            append_torus_arc(
                out,
                p,
                Vector3::new(-45.0, -time * 50.0, 60.0),
                1.04 * s.x,
                0.055 * s.y,
                TAU,
                24,
                12,
                [1.0, 0.62, 0.18],
                [0.85, 0.15, 1.3, MAT_BRUSHED],
            );
        }
        MeshKind::PhysicsCrate => {
            let half = Vector3::new(0.65 * obj.scale.x, 0.65 * obj.scale.y, 0.65 * obj.scale.z);
            append_box_ex(out, obj.position, half, rot, obj.color, base_mat);
            let frame_col = [0.22, 0.28, 0.36];
            append_box_ex(
                out,
                obj.position,
                Vector3::new(half.x * 1.03, half.y * 0.24, half.z * 1.03),
                rot,
                frame_col,
                brushed_mat,
            );
            append_box_ex(
                out,
                obj.position,
                Vector3::new(half.x * 0.24, half.y * 1.03, half.z * 1.03),
                rot,
                [0.14, 0.86, 1.0],
                circuit_mat,
            );
        }
        MeshKind::HoverDrone => {
            let p = obj.position;
            let s = obj.scale;
            append_capsule(
                out,
                p,
                Vector3::new(rot.x, rot.y, rot.z + 90.0),
                0.38 * s.y,
                0.24 * s.x,
                obj.color,
                brushed_mat,
            );
            append_torus_arc(
                out,
                p,
                Vector3::new(12.0 * (time * 3.0).sin(), time * 120.0, 8.0 * (time * 2.3).cos()),
                0.78 * s.x,
                0.065 * s.y,
                TAU,
                24,
                12,
                [0.12, 0.90, 1.0],
                [0.3, 0.12, 1.75, MAT_CIRCUIT],
            );
            for angle_deg in [45.0_f32, 135.0, 225.0, 315.0] {
                let a = angle_deg.to_radians() + yaw;
                let pod_pos = p + Vector3::new(a.cos() * 0.74 * s.x, 0.12 * s.y, a.sin() * 0.74 * s.z);
                append_cylinder(
                    out,
                    pod_pos - Vector3::new(0.0, 0.12 * s.y, 0.0),
                    Vector3::new(0.0, 1.0, 0.0),
                    0.18 * s.x,
                    0.22 * s.y,
                    10,
                    [0.20, 0.24, 0.32],
                    brushed_mat,
                );
                append_sphere(
                    out,
                    pod_pos - Vector3::new(0.0, 0.16 * s.y, 0.0),
                    Vector3::new(0.11 * s.x, 0.06 * s.y, 0.11 * s.z),
                    6,
                    10,
                    [1.0, 0.36, 0.14],
                    [0.1, 0.1, 2.2, MAT_CIRCUIT],
                );
            }
            let eye_dir = rotate_y(Vector3::new(0.0, 0.0, 1.0), yaw);
            let eye_pos = p + eye_dir * (0.46 * s.z);
            append_sphere(
                out,
                eye_pos,
                Vector3::new(0.16 * s.x, 0.12 * s.y, 0.16 * s.z),
                10,
                14,
                [1.0, 0.14, 0.22],
                [0.1, 0.1, 2.8, MAT_CIRCUIT],
            );
        }
        MeshKind::PlasmaOrb => {
            let p = obj.position;
            let s = obj.scale;
            append_sphere(
                out,
                p,
                Vector3::new(0.38 * s.x, 0.38 * s.y, 0.38 * s.z),
                14,
                20,
                obj.color,
                [0.2, 0.08, obj.emissive.max(1.8), MAT_CIRCUIT],
            );
            append_torus_arc(
                out,
                p,
                Vector3::new(45.0, time * 110.0, 0.0),
                0.54 * s.x,
                0.045 * s.y,
                TAU,
                18,
                10,
                [1.0, 0.88, 0.28],
                [0.8, 0.1, 1.8, MAT_CIRCUIT],
            );
        }
        MeshKind::PlayerMech => {
            let s = obj.scale;
            let p = obj.position;
            let speed = Vector3::new(obj.velocity.x, 0.0, obj.velocity.z).magnitude();
            let stride = if speed > 0.25 {
                (time * 10.0).sin() * 0.20 * (speed / 9.0).min(1.0)
            } else {
                0.0
            };

            let dark_metal = [0.65, 0.30, 0.0, MAT_BRUSHED];
            let armor_mat = [
                obj.metallic.max(0.75),
                obj.roughness.min(0.24),
                obj.emissive,
                MAT_BRUSHED,
            ];
            let glow_cyan = [0.2, 0.1, 2.2, MAT_CIRCUIT];

            for (side, leg_stride) in [(-0.26_f32, stride), (0.26_f32, -stride)] {
                let foot_off = rotate_y(Vector3::new(side * s.x, -0.88 * s.y, leg_stride * s.z), yaw);
                append_box(
                    out,
                    p + foot_off,
                    Vector3::new(0.16 * s.x, 0.10 * s.y, 0.26 * s.z),
                    yaw,
                    [0.18, 0.22, 0.28],
                    dark_metal,
                );
                let shin_off = rotate_y(
                    Vector3::new(side * s.x, -0.52 * s.y, leg_stride * 0.55 * s.z),
                    yaw,
                );
                append_box(
                    out,
                    p + shin_off,
                    Vector3::new(0.13 * s.x, 0.32 * s.y, 0.15 * s.z),
                    yaw,
                    [0.24, 0.30, 0.38],
                    dark_metal,
                );
                let knee_off = rotate_y(
                    Vector3::new(side * s.x, -0.22 * s.y, leg_stride * 0.35 * s.z),
                    yaw,
                );
                append_sphere(
                    out,
                    p + knee_off,
                    Vector3::new(0.14 * s.x, 0.14 * s.y, 0.14 * s.z),
                    8,
                    12,
                    [0.12, 0.86, 1.0],
                    glow_cyan,
                );
            }

            let torso_pos = p + Vector3::new(0.0, 0.18 * s.y, 0.0);
            append_box(
                out,
                torso_pos,
                Vector3::new(0.46 * s.x, 0.42 * s.y, 0.32 * s.z),
                yaw,
                obj.color,
                armor_mat,
            );
            let core_pos = p + rotate_y(Vector3::new(0.0, 0.22 * s.y, 0.33 * s.z), yaw);
            append_torus_arc(
                out,
                core_pos,
                Vector3::new(90.0, obj.rotation_deg.y, 0.0),
                0.16 * s.x,
                0.045 * s.y,
                TAU,
                16,
                10,
                [0.15, 0.95, 1.0],
                glow_cyan,
            );

            for side in [-0.58_f32, 0.58_f32] {
                let sh_pos = p + rotate_y(Vector3::new(side * s.x, 0.42 * s.y, 0.0), yaw);
                append_box(
                    out,
                    sh_pos,
                    Vector3::new(0.18 * s.x, 0.20 * s.y, 0.26 * s.z),
                    yaw,
                    obj.color,
                    armor_mat,
                );
            }

            let head_pos = p + Vector3::new(0.0, 0.78 * s.y, 0.0);
            append_sphere(
                out,
                head_pos,
                Vector3::new(0.28 * s.x, 0.25 * s.y, 0.28 * s.z),
                12,
                16,
                [0.88, 0.92, 0.98],
                armor_mat,
            );
            let visor_pos = head_pos + rotate_y(Vector3::new(0.0, 0.02 * s.y, 0.22 * s.z), yaw);
            append_box(
                out,
                visor_pos,
                Vector3::new(0.22 * s.x, 0.07 * s.y, 0.10 * s.z),
                yaw,
                [0.10, 0.95, 1.0],
                glow_cyan,
            );

            let gun_dir = rotate_y(Vector3::new(0.0, 0.0, 1.0), yaw);
            let gun_base = p + rotate_y(Vector3::new(0.56 * s.x, 0.18 * s.y, 0.12 * s.z), yaw);
            append_cylinder(
                out,
                gun_base,
                gun_dir,
                0.095 * s.x,
                0.78 * s.z,
                12,
                [0.20, 0.25, 0.32],
                dark_metal,
            );
            let muzzle_pos = gun_base + gun_dir * (0.80 * s.z);
            append_sphere(
                out,
                muzzle_pos,
                Vector3::new(0.11 * s.x, 0.11 * s.y, 0.11 * s.z),
                8,
                12,
                [0.15, 0.96, 1.0],
                glow_cyan,
            );

            let pack_pos = p + rotate_y(Vector3::new(0.0, 0.22 * s.y, -0.36 * s.z), yaw);
            append_box(
                out,
                pack_pos,
                Vector3::new(0.30 * s.x, 0.28 * s.y, 0.14 * s.z),
                yaw,
                [0.22, 0.26, 0.34],
                dark_metal,
            );
            for jet_x in [-0.16_f32, 0.16_f32] {
                let jet_pos = p + rotate_y(Vector3::new(jet_x * s.x, -0.06 * s.y, -0.38 * s.z), yaw);
                append_sphere(
                    out,
                    jet_pos,
                    Vector3::new(0.08 * s.x, 0.10 * s.y, 0.08 * s.z),
                    8,
                    10,
                    [1.0, 0.52, 0.14],
                    [0.1, 0.1, 2.4, MAT_CIRCUIT],
                );
            }
        }
    }

    if selected {
        let (bmin, bmax) = obj.world_aabb();
        let pad = Vector3::new(0.06, 0.06, 0.06);
        let min = bmin - pad;
        let max = bmax + pad;
        let t = 0.028;
        let wire_col = [1.0, 0.84, 0.18];
        let wire_mat = [0.0, 1.0, 1.0, MAT_UNLIT];

        let edges = [
            (
                Vector3::new(min.x, min.y, min.z),
                Vector3::new(max.x, min.y, min.z),
            ),
            (
                Vector3::new(max.x, min.y, min.z),
                Vector3::new(max.x, min.y, max.z),
            ),
            (
                Vector3::new(max.x, min.y, max.z),
                Vector3::new(min.x, min.y, max.z),
            ),
            (
                Vector3::new(min.x, min.y, max.z),
                Vector3::new(min.x, min.y, min.z),
            ),
            (
                Vector3::new(min.x, max.y, min.z),
                Vector3::new(max.x, max.y, min.z),
            ),
            (
                Vector3::new(max.x, max.y, min.z),
                Vector3::new(max.x, max.y, max.z),
            ),
            (
                Vector3::new(max.x, max.y, max.z),
                Vector3::new(min.x, max.y, max.z),
            ),
            (
                Vector3::new(min.x, max.y, max.z),
                Vector3::new(min.x, max.y, min.z),
            ),
            (
                Vector3::new(min.x, min.y, min.z),
                Vector3::new(min.x, max.y, min.z),
            ),
            (
                Vector3::new(max.x, min.y, min.z),
                Vector3::new(max.x, max.y, min.z),
            ),
            (
                Vector3::new(max.x, min.y, max.z),
                Vector3::new(max.x, max.y, max.z),
            ),
            (
                Vector3::new(min.x, min.y, max.z),
                Vector3::new(min.x, max.y, max.z),
            ),
        ];
        for (a, b) in edges {
            let center = (a + b) * 0.5;
            let span = b - a;
            let half = Vector3::new(
                (span.x.abs() * 0.5).max(t),
                (span.y.abs() * 0.5).max(t),
                (span.z.abs() * 0.5).max(t),
            );
            append_box(out, center, half, 0.0, wire_col, wire_mat);
        }
    }
}

pub(crate) fn append_transform_gizmo(
    out: &mut Vec<Vertex3D>,
    origin: Vector3<f32>,
    mode: GizmoMode,
    active_axis: GizmoAxis,
    cam_dist: f32,
) {
    let scale = (cam_dist * 0.13).clamp(0.95, 3.6);
    let shaft_len = 1.45 * scale;
    let shaft_r = 0.042 * scale;
    let tip_r = 0.125 * scale;
    let tip_len = 0.36 * scale;
    let unlit = [0.0, 1.0, 1.0, MAT_UNLIT];

    let x_col = if active_axis == GizmoAxis::X {
        [1.0, 0.95, 0.35]
    } else {
        [0.98, 0.22, 0.28]
    };
    let y_col = if active_axis == GizmoAxis::Y {
        [1.0, 0.95, 0.35]
    } else {
        [0.22, 0.95, 0.38]
    };
    let z_col = if active_axis == GizmoAxis::Z {
        [1.0, 0.95, 0.35]
    } else {
        [0.24, 0.58, 1.00]
    };

    append_sphere(
        out,
        origin,
        Vector3::new(0.095 * scale, 0.095 * scale, 0.095 * scale),
        8,
        12,
        [0.95, 0.96, 1.0],
        unlit,
    );

    if mode == GizmoMode::Rotate {
        append_torus_arc(
            out,
            origin,
            Vector3::new(0.0, 0.0, 90.0),
            shaft_len * 0.85,
            shaft_r * 0.85,
            TAU,
            28,
            10,
            x_col,
            unlit,
        );
        append_torus_arc(
            out,
            origin,
            Vector3::new(0.0, 0.0, 0.0),
            shaft_len * 0.85,
            shaft_r * 0.85,
            TAU,
            28,
            10,
            y_col,
            unlit,
        );
        append_torus_arc(
            out,
            origin,
            Vector3::new(90.0, 0.0, 0.0),
            shaft_len * 0.85,
            shaft_r * 0.85,
            TAU,
            28,
            10,
            z_col,
            unlit,
        );
        return;
    }

    let axes = [
        (Vector3::new(1.0, 0.0, 0.0), x_col),
        (Vector3::new(0.0, 1.0, 0.0), y_col),
        (Vector3::new(0.0, 0.0, 1.0), z_col),
    ];

    for (axis, col) in axes {
        append_cylinder(out, origin, axis, shaft_r, shaft_len, 12, col, unlit);
        let tip_base = origin + axis * shaft_len;
        match mode {
            GizmoMode::Translate => {
                append_cone(out, tip_base, axis, tip_r, tip_len, 14, col, unlit);
            }
            GizmoMode::Scale => {
                append_box(
                    out,
                    tip_base + axis * (tip_r * 0.8),
                    Vector3::new(tip_r * 0.85, tip_r * 0.85, tip_r * 0.85),
                    0.0,
                    col,
                    unlit,
                );
            }
            GizmoMode::Rotate => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_scene_object_and_gizmo_emit_finite_vertices() {
        let obj = SceneObject3D {
            id: 1,
            name: "Crate".into(),
            kind: MeshKind::PhysicsCrate,
            position: Vector3::new(0.0, 1.0, 0.0),
            rotation_deg: Vector3::new(0.0, 30.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.2, 0.7, 0.9],
            metallic: 0.4,
            roughness: 0.3,
            emissive: 0.2,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 10.0,
            max_hp: 10.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        };
        let mut verts = Vec::new();
        append_scene_object(&mut verts, &obj, true, 1.0);
        append_transform_gizmo(&mut verts, obj.position, GizmoMode::Translate, GizmoAxis::X, 12.0);
        assert!(!verts.is_empty());
        assert!(verts.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
    }
}
