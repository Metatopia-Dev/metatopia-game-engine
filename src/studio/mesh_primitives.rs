use super::math_utils::rotate_xyz;
use super::types::{MAX_VERTS, Vertex3D};
use cgmath::{InnerSpace, Vector3};
use std::f32::consts::{PI, TAU};

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_quad(
    out: &mut Vec<Vertex3D>,
    p0: Vector3<f32>,
    p1: Vector3<f32>,
    p2: Vector3<f32>,
    p3: Vector3<f32>,
    normal: Vector3<f32>,
    color: [f32; 3],
    mat: [f32; 4],
) {
    if out.len() + 6 > MAX_VERTS {
        return;
    }
    let n = [normal.x, normal.y, normal.z];
    let v0 = Vertex3D {
        pos: [p0.x, p0.y, p0.z],
        normal: n,
        color,
        mat,
    };
    let v1 = Vertex3D {
        pos: [p1.x, p1.y, p1.z],
        normal: n,
        color,
        mat,
    };
    let v2 = Vertex3D {
        pos: [p2.x, p2.y, p2.z],
        normal: n,
        color,
        mat,
    };
    let v3 = Vertex3D {
        pos: [p3.x, p3.y, p3.z],
        normal: n,
        color,
        mat,
    };
    out.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
}

pub(crate) fn append_box_ex(
    out: &mut Vec<Vertex3D>,
    center: Vector3<f32>,
    half: Vector3<f32>,
    rot_deg: Vector3<f32>,
    color: [f32; 3],
    mat: [f32; 4],
) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [0.0, 1.0, 0.0],
            [
                [-1.0, 1.0, -1.0],
                [-1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, -1.0],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-1.0, -1.0, 1.0],
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, -1.0, 1.0],
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                [1.0, -1.0, 1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-1.0, -1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [-1.0, 1.0, -1.0],
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [1.0, -1.0, -1.0],
                [-1.0, -1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [1.0, 1.0, -1.0],
            ],
        ),
    ];

    for (n_raw, corners) in faces {
        let wn = rotate_xyz(Vector3::new(n_raw[0], n_raw[1], n_raw[2]), rot_deg).normalize();
        let pts: Vec<Vector3<f32>> = corners
            .iter()
            .map(|c| {
                let local = Vector3::new(c[0] * half.x, c[1] * half.y, c[2] * half.z);
                center + rotate_xyz(local, rot_deg)
            })
            .collect();
        push_quad(out, pts[0], pts[1], pts[2], pts[3], wn, color, mat);
    }
}

pub(crate) fn append_box(
    out: &mut Vec<Vertex3D>,
    center: Vector3<f32>,
    half: Vector3<f32>,
    yaw_rad: f32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    append_box_ex(
        out,
        center,
        half,
        Vector3::new(0.0, yaw_rad.to_degrees(), 0.0),
        color,
        mat,
    );
}

pub(crate) fn append_sphere(
    out: &mut Vec<Vertex3D>,
    center: Vector3<f32>,
    radii: Vector3<f32>,
    stacks: u32,
    slices: u32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    for i in 0..stacks {
        let v0 = i as f32 / stacks as f32;
        let v1 = (i + 1) as f32 / stacks as f32;
        let phi0 = v0 * PI - PI * 0.5;
        let phi1 = v1 * PI - PI * 0.5;

        for j in 0..slices {
            if out.len() + 6 > MAX_VERTS {
                return;
            }
            let u0 = j as f32 / slices as f32;
            let u1 = (j + 1) as f32 / slices as f32;
            let th0 = u0 * TAU;
            let th1 = u1 * TAU;

            let sample = |phi: f32, th: f32| -> Vertex3D {
                let (sp, cp) = phi.sin_cos();
                let (st, ct) = th.sin_cos();
                let unit = Vector3::new(cp * ct, sp, cp * st);
                let pos = center + Vector3::new(unit.x * radii.x, unit.y * radii.y, unit.z * radii.z);
                let n = Vector3::new(
                    unit.x / radii.x.max(0.01),
                    unit.y / radii.y.max(0.01),
                    unit.z / radii.z.max(0.01),
                )
                .normalize();
                Vertex3D {
                    pos: [pos.x, pos.y, pos.z],
                    normal: [n.x, n.y, n.z],
                    color,
                    mat,
                }
            };

            let p00 = sample(phi0, th0);
            let p10 = sample(phi0, th1);
            let p11 = sample(phi1, th1);
            let p01 = sample(phi1, th0);
            out.extend_from_slice(&[p00, p11, p10, p00, p01, p11]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_cylinder(
    out: &mut Vec<Vertex3D>,
    base: Vector3<f32>,
    axis: Vector3<f32>,
    radius: f32,
    length: f32,
    slices: u32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    let dir = axis.normalize();
    let up_ref = if dir.y.abs() < 0.9 {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(1.0, 0.0, 0.0)
    };
    let right = dir.cross(up_ref).normalize();
    let forward = right.cross(dir).normalize();
    let top = base + dir * length;

    for i in 0..slices {
        if out.len() + 12 > MAX_VERTS {
            return;
        }
        let a0 = (i as f32 / slices as f32) * TAU;
        let a1 = ((i + 1) as f32 / slices as f32) * TAU;
        let n0 = (right * a0.cos() + forward * a0.sin()).normalize();
        let n1 = (right * a1.cos() + forward * a1.sin()).normalize();

        let b0 = base + n0 * radius;
        let b1 = base + n1 * radius;
        let t1 = top + n1 * radius;
        let t0 = top + n0 * radius;

        let v_b0 = Vertex3D {
            pos: [b0.x, b0.y, b0.z],
            normal: [n0.x, n0.y, n0.z],
            color,
            mat,
        };
        let v_b1 = Vertex3D {
            pos: [b1.x, b1.y, b1.z],
            normal: [n1.x, n1.y, n1.z],
            color,
            mat,
        };
        let v_t1 = Vertex3D {
            pos: [t1.x, t1.y, t1.z],
            normal: [n1.x, n1.y, n1.z],
            color,
            mat,
        };
        let v_t0 = Vertex3D {
            pos: [t0.x, t0.y, t0.z],
            normal: [n0.x, n0.y, n0.z],
            color,
            mat,
        };
        out.extend_from_slice(&[v_b0, v_b1, v_t1, v_b0, v_t1, v_t0]);

        let top_n = [dir.x, dir.y, dir.z];
        out.extend_from_slice(&[
            Vertex3D {
                pos: [top.x, top.y, top.z],
                normal: top_n,
                color,
                mat,
            },
            Vertex3D {
                pos: [t0.x, t0.y, t0.z],
                normal: top_n,
                color,
                mat,
            },
            Vertex3D {
                pos: [t1.x, t1.y, t1.z],
                normal: top_n,
                color,
                mat,
            },
        ]);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_cone(
    out: &mut Vec<Vertex3D>,
    base: Vector3<f32>,
    axis: Vector3<f32>,
    radius: f32,
    length: f32,
    slices: u32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    let dir = axis.normalize();
    let up_ref = if dir.y.abs() < 0.9 {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(1.0, 0.0, 0.0)
    };
    let right = dir.cross(up_ref).normalize();
    let forward = right.cross(dir).normalize();
    let tip = base + dir * length;

    for i in 0..slices {
        if out.len() + 6 > MAX_VERTS {
            return;
        }
        let a0 = (i as f32 / slices as f32) * TAU;
        let a1 = ((i + 1) as f32 / slices as f32) * TAU;
        let n0 = (right * a0.cos() + forward * a0.sin() + dir * 0.35).normalize();
        let n1 = (right * a1.cos() + forward * a1.sin() + dir * 0.35).normalize();
        let b0 = base + (right * a0.cos() + forward * a0.sin()) * radius;
        let b1 = base + (right * a1.cos() + forward * a1.sin()) * radius;

        out.extend_from_slice(&[
            Vertex3D {
                pos: [b0.x, b0.y, b0.z],
                normal: [n0.x, n0.y, n0.z],
                color,
                mat,
            },
            Vertex3D {
                pos: [b1.x, b1.y, b1.z],
                normal: [n1.x, n1.y, n1.z],
                color,
                mat,
            },
            Vertex3D {
                pos: [tip.x, tip.y, tip.z],
                normal: [dir.x, dir.y, dir.z],
                color,
                mat,
            },
        ]);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_torus_arc(
    out: &mut Vec<Vertex3D>,
    center: Vector3<f32>,
    rot_deg: Vector3<f32>,
    major_r: f32,
    minor_r: f32,
    arc_rad: f32,
    major_seg: u32,
    minor_seg: u32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    for i in 0..major_seg {
        let u0 = (i as f32 / major_seg as f32) * arc_rad;
        let u1 = ((i + 1) as f32 / major_seg as f32) * arc_rad;
        for j in 0..minor_seg {
            if out.len() + 6 > MAX_VERTS {
                return;
            }
            let v0 = (j as f32 / minor_seg as f32) * TAU;
            let v1 = ((j + 1) as f32 / minor_seg as f32) * TAU;

            let sample = |u: f32, v: f32| -> Vertex3D {
                let (su, cu) = u.sin_cos();
                let (sv, cv) = v.sin_cos();
                let r = major_r + minor_r * cv;
                let local_pos = Vector3::new(r * cu, minor_r * sv, r * su);
                let local_n = Vector3::new(cv * cu, sv, cv * su).normalize();
                let wp = center + rotate_xyz(local_pos, rot_deg);
                let wn = rotate_xyz(local_n, rot_deg).normalize();
                Vertex3D {
                    pos: [wp.x, wp.y, wp.z],
                    normal: [wn.x, wn.y, wn.z],
                    color,
                    mat,
                }
            };

            let p00 = sample(u0, v0);
            let p10 = sample(u1, v0);
            let p11 = sample(u1, v1);
            let p01 = sample(u0, v1);
            out.extend_from_slice(&[p00, p10, p11, p00, p11, p01]);
        }
    }
}

pub(crate) fn append_capsule(
    out: &mut Vec<Vertex3D>,
    center: Vector3<f32>,
    rot_deg: Vector3<f32>,
    radius: f32,
    half_height: f32,
    color: [f32; 3],
    mat: [f32; 4],
) {
    let axis = rotate_xyz(Vector3::new(0.0, 1.0, 0.0), rot_deg).normalize();
    let base = center - axis * half_height;
    let top = center + axis * half_height;
    append_cylinder(out, base, axis, radius, half_height * 2.0, 16, color, mat);
    append_sphere(out, base, Vector3::new(radius, radius, radius), 8, 14, color, mat);
    append_sphere(out, top, Vector3::new(radius, radius, radius), 8, 14, color, mat);
}
