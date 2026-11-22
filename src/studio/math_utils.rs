use super::types::{GizmoAxis, SHADOW_MAP_SIZE};
use cgmath::{InnerSpace, Matrix4, Point3, Vector3};

pub(crate) fn mat4_to_array(m: Matrix4<f32>) -> [[f32; 4]; 4] {
    [
        [m.x.x, m.x.y, m.x.z, m.x.w],
        [m.y.x, m.y.y, m.y.z, m.y.w],
        [m.z.x, m.z.y, m.z.z, m.z.w],
        [m.w.x, m.w.y, m.w.z, m.w.w],
    ]
}

#[rustfmt::skip]
pub(crate) const OPENGL_TO_WGPU_MATRIX: Matrix4<f32> = Matrix4::new(
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 0.5, 0.0,
    0.0, 0.0, 0.5, 1.0,
);

pub(crate) fn build_light_view_proj(sun_dir: Vector3<f32>) -> Matrix4<f32> {
    let dir = sun_dir.normalize();
    let half_extent = 25.0_f32;
    let near = 1.0_f32;
    let far = 86.0_f32;
    let eye = Point3::new(dir.x * 40.0, dir.y * 40.0, dir.z * 40.0);
    let up = if dir.y.abs() > 0.95 {
        Vector3::new(0.0, 0.0, 1.0)
    } else {
        Vector3::new(0.0, 1.0, 0.0)
    };
    let light_view = Matrix4::look_at_rh(eye, Point3::new(0.0, 0.0, 0.0), up);

    let sx = 1.0 / half_extent;
    let sy = 1.0 / half_extent;
    let sz = -2.0 / (far - near);
    let tz = -(far + near) / (far - near);
    let ortho_gl = Matrix4::new(
        sx, 0.0, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 0.0, sz, 0.0, 0.0, 0.0, tz, 1.0,
    );
    let mut lvp = OPENGL_TO_WGPU_MATRIX * ortho_gl * light_view;

    // Snap light-space translation to shadow-map texel grid to eliminate edge swimming
    let half_res = (SHADOW_MAP_SIZE as f32) * 0.5;
    lvp.w.x = (lvp.w.x * half_res).round() / half_res;
    lvp.w.y = (lvp.w.y * half_res).round() / half_res;
    lvp
}

pub(crate) fn rotate_xyz(v: Vector3<f32>, rot_deg: Vector3<f32>) -> Vector3<f32> {
    let rx = rot_deg.x.to_radians();
    let ry = rot_deg.y.to_radians();
    let rz = rot_deg.z.to_radians();

    let (sz, cz) = rz.sin_cos();
    let v1 = Vector3::new(v.x * cz - v.y * sz, v.x * sz + v.y * cz, v.z);
    let (sx, cx) = rx.sin_cos();
    let v2 = Vector3::new(v1.x, v1.y * cx - v1.z * sx, v1.y * sx + v1.z * cx);
    let (sy, cy) = ry.sin_cos();
    Vector3::new(v2.x * cy + v2.z * sy, v2.y, -v2.x * sy + v2.z * cy)
}

pub(crate) fn rotate_y(v: Vector3<f32>, yaw_rad: f32) -> Vector3<f32> {
    let (s, c) = yaw_rad.sin_cos();
    Vector3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
}

pub(crate) fn screen_to_world_ray(
    cursor_px: (f32, f32),
    screen_size: (f32, f32),
    inv_view_proj: Matrix4<f32>,
) -> (Vector3<f32>, Vector3<f32>) {
    let nx = (2.0 * cursor_px.0 / screen_size.0.max(1.0)) - 1.0;
    let ny = 1.0 - (2.0 * cursor_px.1 / screen_size.1.max(1.0));

    let near_h = inv_view_proj * cgmath::Vector4::new(nx, ny, 0.0, 1.0);
    let far_h = inv_view_proj * cgmath::Vector4::new(nx, ny, 1.0, 1.0);

    let near = near_h.truncate() / near_h.w;
    let far = far_h.truncate() / far_h.w;
    let dir = (far - near).normalize();
    (near, dir)
}

pub(crate) fn ray_aabb_intersect(
    ro: Vector3<f32>,
    rd: Vector3<f32>,
    bmin: Vector3<f32>,
    bmax: Vector3<f32>,
) -> Option<f32> {
    let mut tmin = 0.001_f32;
    let mut tmax = 1000.0_f32;

    for i in 0..3 {
        let inv_d = 1.0 / rd[i].abs().max(1e-6) * rd[i].signum();
        let mut t0 = (bmin[i] - ro[i]) * inv_d;
        let mut t1 = (bmax[i] - ro[i]) * inv_d;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        tmin = tmin.max(t0);
        tmax = tmax.min(t1);
        if tmax < tmin {
            return None;
        }
    }
    Some(tmin)
}

pub(crate) fn pick_gizmo_axis(
    ro: Vector3<f32>,
    rd: Vector3<f32>,
    origin: Vector3<f32>,
    cam_dist: f32,
) -> GizmoAxis {
    let scale = (cam_dist * 0.13).clamp(0.95, 3.6);
    let len = 1.85 * scale;
    let thick = 0.22 * scale;

    let x_hit = ray_aabb_intersect(
        ro,
        rd,
        origin + Vector3::new(0.1, -thick, -thick),
        origin + Vector3::new(len, thick, thick),
    );
    let y_hit = ray_aabb_intersect(
        ro,
        rd,
        origin + Vector3::new(-thick, 0.1, -thick),
        origin + Vector3::new(thick, len, thick),
    );
    let z_hit = ray_aabb_intersect(
        ro,
        rd,
        origin + Vector3::new(-thick, -thick, 0.1),
        origin + Vector3::new(thick, thick, len),
    );

    let mut best = (GizmoAxis::None, f32::MAX);
    if let Some(t) = x_hit.filter(|&t| t < best.1) {
        best = (GizmoAxis::X, t);
    }
    if let Some(t) = y_hit.filter(|&t| t < best.1) {
        best = (GizmoAxis::Y, t);
    }
    if let Some(t) = z_hit.filter(|&t| t < best.1) {
        best = (GizmoAxis::Z, t);
    }
    best.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_helpers_preserve_vector_norm() {
        let v = Vector3::new(1.25, -0.5, 2.0);
        let r1 = rotate_xyz(v, Vector3::new(25.0, 45.0, -15.0));
        let r2 = rotate_y(v, 0.75);
        assert!((r1.magnitude() - v.magnitude()).abs() < 1e-4);
        assert!((r2.magnitude() - v.magnitude()).abs() < 1e-4);
    }

    #[test]
    fn ray_aabb_and_gizmo_axis_picking_hit_expected_targets() {
        let hit = ray_aabb_intersect(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::new(0.0, 0.0, -1.0),
            Vector3::new(-1.0, -1.0, -1.0),
            Vector3::new(1.0, 1.0, 1.0),
        );
        assert!(hit.is_some());
        let miss = ray_aabb_intersect(
            Vector3::new(0.0, 5.0, 5.0),
            Vector3::new(0.0, 0.0, -1.0),
            Vector3::new(-1.0, -1.0, -1.0),
            Vector3::new(1.0, 1.0, 1.0),
        );
        assert!(miss.is_none());

        let origin = Vector3::new(0.0, 0.0, 0.0);
        assert_eq!(
            pick_gizmo_axis(
                Vector3::new(1.0, 0.0, 4.0),
                Vector3::new(0.0, 0.0, -1.0),
                origin,
                10.0
            ),
            GizmoAxis::X
        );
        assert_eq!(
            pick_gizmo_axis(
                Vector3::new(0.0, 1.0, 4.0),
                Vector3::new(0.0, 0.0, -1.0),
                origin,
                10.0
            ),
            GizmoAxis::Y
        );
    }
}
