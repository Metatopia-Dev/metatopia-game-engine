use super::math_utils::{OPENGL_TO_WGPU_MATRIX, build_light_view_proj, mat4_to_array, rotate_y};
use super::mesh_builder::{append_scene_object, append_transform_gizmo};
use super::mesh_primitives::{append_box, append_sphere};
use super::state::Metatopia3DEngineState;
use super::types::{
    MAT_CIRCUIT, MeshKind, Particle3D, Projectile3D, SHADOW_MAP_SIZE, SceneObject3D, SceneUniform, Vertex3D,
};
use cgmath::{InnerSpace, Matrix4, Point3, Rad, SquareMatrix, Vector3, perspective};
use std::f32::consts::TAU;

impl Metatopia3DEngineState {
    pub(crate) fn log(&mut self, msg: impl Into<String>) {
        self.console_logs.push(msg.into());
        if self.console_logs.len() > 60 {
            self.console_logs.remove(0);
        }
    }

    pub(crate) fn camera_eye(&self) -> Vector3<f32> {
        let cp = self.cam_pitch.cos();
        let sp = self.cam_pitch.sin();
        let sy = self.cam_yaw.sin();
        let cy = self.cam_yaw.cos();
        self.cam_target
            + Vector3::new(
                self.cam_distance * cp * sy,
                self.cam_distance * sp,
                self.cam_distance * cp * cy,
            )
    }

    pub(crate) fn sun_direction(&self) -> Vector3<f32> {
        let az = self.sun_azimuth_deg.to_radians();
        let el = self.sun_elevation_deg.to_radians();
        Vector3::new(el.cos() * az.sin(), el.sin(), el.cos() * az.cos()).normalize()
    }

    pub(crate) fn view_proj_matrices(&self, aspect: f32) -> (Matrix4<f32>, Matrix4<f32>) {
        let eye = self.camera_eye();
        let view = Matrix4::look_at_rh(
            Point3::new(eye.x, eye.y, eye.z),
            Point3::new(self.cam_target.x, self.cam_target.y, self.cam_target.z),
            Vector3::new(0.0, 1.0, 0.0),
        );
        let proj = OPENGL_TO_WGPU_MATRIX
            * perspective(Rad(self.cam_fov_deg.to_radians()), aspect.max(0.2), 0.1, 220.0);
        let vp = proj * view;
        let inv_vp = vp.invert().unwrap_or_else(Matrix4::identity);
        (vp, inv_vp)
    }

    pub(crate) fn start_play_mode(&mut self) {
        if !self.play_mode {
            self.initial_snapshot = self.objects.clone();
            self.play_mode = true;
            self.projectiles.clear();
            self.particles.clear();
            self.score = 0;
            self.enemies_defeated = 0;
            self.wave_number = 1;
            self.player_hp = 100.0;
            self.weapon_heat = 0.0;
            self.hit_marker_timer = 0.0;
            self.shader_debug_view = 0;
            self.log("[PLAY] ▶ Entered Play Mode: Rigid-Body Physics, Turret & Hover-Drone AI active!");
        }
    }

    pub(crate) fn stop_play_mode(&mut self) {
        if self.play_mode {
            self.objects = self.initial_snapshot.clone();
            self.play_mode = false;
            self.projectiles.clear();
            self.particles.clear();
            self.hit_marker_timer = 0.0;
            self.cam_target = Vector3::new(0.0, 1.35, -1.2);
            self.log("[STOP] ⏹ Restored Scene Snapshot back to Editor state.");
        }
    }

    pub(crate) fn spawn_prefab(&mut self, kind: MeshKind) {
        let id = self.next_id;
        self.next_id += 1;
        let offset = ((id as f32 * 1.7).sin()) * 2.2;
        let (pos, col, grav, stat) = match kind {
            MeshKind::PhysicsCrate => (Vector3::new(offset, 4.2, 0.4), [0.96, 0.56, 0.16], true, false),
            MeshKind::HoverDrone => (Vector3::new(offset, 2.5, -3.6), [0.95, 0.20, 0.30], false, false),
            MeshKind::TurretTower => (Vector3::new(offset, 1.45, -4.5), [0.30, 0.35, 0.44], false, false),
            MeshKind::SciFiArchway => (Vector3::new(offset, 0.0, -5.0), [0.24, 0.30, 0.40], false, true),
            MeshKind::EnergyCore => (Vector3::new(offset, 2.0, -2.0), [0.15, 0.92, 1.00], false, false),
            MeshKind::CyberPillar => (Vector3::new(offset, 1.8, -1.5), [0.26, 0.30, 0.38], false, true),
            MeshKind::PlasmaOrb => (Vector3::new(offset, 1.4, 1.0), [1.0, 0.85, 0.20], false, false),
            MeshKind::StepPlatform => (Vector3::new(offset, 0.8, 1.5), [0.22, 0.28, 0.36], false, true),
            MeshKind::JumpPad => (Vector3::new(offset, 0.18, 2.0), [0.12, 0.98, 0.56], false, true),
            _ => (Vector3::new(0.0, 1.5, 0.0), [0.5, 0.6, 0.7], false, false),
        };
        let name = format!("{}_{:02}", kind.label().replace(' ', "_"), id);
        self.objects.push(SceneObject3D {
            id,
            name: name.clone(),
            kind,
            position: pos,
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: col,
            metallic: 0.68,
            roughness: 0.24,
            emissive: if matches!(
                kind,
                MeshKind::EnergyCore | MeshKind::PlasmaOrb | MeshKind::JumpPad
            ) {
                1.45
            } else {
                0.15
            },
            has_gravity: grav,
            is_static: stat,
            alive: true,
            hp: 110.0,
            max_hp: 110.0,
            ai_phase: id as f32,
            fire_cooldown: 1.2,
        });
        self.selected_id = Some(id);
        self.log(format!(
            "[SPAWN] Added 3D Prefab '{}' (ID #{}) at ({:.1}, {:.1}, {:.1})",
            name, id, pos.x, pos.y, pos.z
        ));
    }

    pub(crate) fn spawn_spark_burst(&mut self, center: Vector3<f32>, color: [f32; 3], count: usize) {
        for i in 0..count {
            let a = (i as f32 / count as f32) * TAU + (center.x + center.z);
            let elev = ((i * 7) % 11) as f32 / 11.0 * 1.2 - 0.15;
            let speed = 3.2 + ((i * 13) % 9) as f32 * 0.75;
            let vel = Vector3::new(a.cos() * speed, elev * speed + 2.8, a.sin() * speed);
            self.particles.push(Particle3D {
                pos: center,
                vel,
                color,
                size: 0.12,
                life: 0.62,
                max_life: 0.62,
            });
        }
    }

    pub(crate) fn fire_player_plasma(&mut self) {
        let Some(player_idx) = self
            .objects
            .iter()
            .position(|o| o.kind == MeshKind::PlayerMech && o.alive)
        else {
            return;
        };
        let p_pos = self.objects[player_idx].position;

        // Find nearest alive hostile (HoverDrone or TurretTower) for 3D tactical lock-on
        let nearest_hostile = self
            .objects
            .iter()
            .filter(|o| o.alive && matches!(o.kind, MeshKind::HoverDrone | MeshKind::TurretTower))
            .min_by(|a, b| {
                (a.position - p_pos)
                    .magnitude2()
                    .partial_cmp(&(b.position - p_pos).magnitude2())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|o| o.position);

        if let Some(target_pos) = nearest_hostile {
            let to_t = target_pos - p_pos;
            self.objects[player_idx].rotation_deg.y = to_t.x.atan2(to_t.z).to_degrees();
        }

        let yaw = self.objects[player_idx].rotation_deg.y.to_radians();
        let fwd = rotate_y(Vector3::new(0.0, 0.0, 1.0), yaw).normalize();
        let muzzle = p_pos + rotate_y(Vector3::new(0.56, 0.20, 0.95), yaw);
        let aim_dir = nearest_hostile.map(|t| (t - muzzle).normalize()).unwrap_or(fwd);

        self.projectiles.push(Projectile3D {
            pos: muzzle,
            vel: aim_dir * 34.0,
            color: [0.12, 0.95, 1.0],
            ttl: 2.2,
            from_enemy: false,
        });
        self.weapon_heat = (self.weapon_heat + 0.12).min(1.0);
        self.spawn_spark_burst(muzzle, [0.2, 0.95, 1.0], 5);
    }

    pub(crate) fn step_physics_and_gameplay(&mut self, dt: f32, time: f32, held_keys: &[bool; 10]) {
        if let Some(ast) = self.script_ast.as_ref() {
            let _ = self
                .script_engine
                .execute_update(ast, &mut self.script_entity, dt);
        }
        let emissive_boost = self.script_entity.emissive.clamp(0.4, 2.5);

        for obj in &mut self.objects {
            if !obj.alive {
                continue;
            }
            match obj.kind {
                MeshKind::EnergyCore => {
                    obj.rotation_deg.y = (obj.rotation_deg.y + dt * 45.0) % 360.0;
                    obj.emissive = 1.35 * emissive_boost;
                    if self.play_mode {
                        obj.position.y = 2.75 + (time * 2.2).sin() * 0.22;
                    }
                }
                MeshKind::PlasmaOrb => {
                    obj.rotation_deg.y = (obj.rotation_deg.y + dt * 95.0) % 360.0;
                    obj.position.y = 1.25 + (time * 3.0 + obj.ai_phase).sin() * 0.16;
                }
                _ => {}
            }
        }

        if !self.play_mode {
            return;
        }

        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.weapon_heat = (self.weapon_heat - dt * 0.38).max(0.0);
        self.hit_marker_timer = (self.hit_marker_timer - dt).max(0.0);

        let mut player_pos = Vector3::new(0.0, 1.05, 2.0);
        if let Some(player_idx) = self
            .objects
            .iter()
            .position(|o| o.kind == MeshKind::PlayerMech && o.alive)
        {
            let mut move_vec = Vector3::new(0.0, 0.0, 0.0);
            let cam_fwd = Vector3::new(-self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos()).normalize();
            let cam_right = Vector3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin()).normalize();

            if held_keys[0] {
                move_vec += cam_fwd;
            }
            if held_keys[1] {
                move_vec -= cam_fwd;
            }
            if held_keys[2] {
                move_vec -= cam_right;
            }
            if held_keys[3] {
                move_vec += cam_right;
            }

            if move_vec.magnitude2() > 0.01 {
                let dir = move_vec.normalize();
                self.objects[player_idx].velocity.x = dir.x * 7.5;
                self.objects[player_idx].velocity.z = dir.z * 7.5;
                let target_yaw = dir.x.atan2(dir.z).to_degrees();
                self.objects[player_idx].rotation_deg.y = target_yaw;
            } else {
                self.objects[player_idx].velocity.x *= 0.82;
                self.objects[player_idx].velocity.z *= 0.82;
            }

            if held_keys[4] && self.objects[player_idx].position.y <= 1.35 {
                self.objects[player_idx].velocity.y = 10.2;
                let p = self.objects[player_idx].position;
                self.spawn_spark_burst(p - Vector3::new(0.0, 0.85, 0.0), [1.0, 0.58, 0.14], 14);
            }

            self.objects[player_idx].position.x = self.objects[player_idx].position.x.clamp(-5.8, 5.8);
            self.objects[player_idx].position.z = self.objects[player_idx].position.z.clamp(-6.2, 5.8);
            player_pos = self.objects[player_idx].position;
            self.cam_target =
                self.cam_target * 0.88 + (player_pos * 0.55 + Vector3::new(0.0, 1.25, -1.8) * 0.45) * 0.12;
        }

        if held_keys[5] && self.fire_cooldown <= 0.0 {
            self.fire_player_plasma();
            self.fire_cooldown = 0.28;
        }

        let jump_pads: Vec<Vector3<f32>> = self
            .objects
            .iter()
            .filter(|o| o.kind == MeshKind::JumpPad && o.alive)
            .map(|o| o.position)
            .collect();

        let mut spark_events: Vec<(Vector3<f32>, [f32; 3], usize)> = Vec::new();
        let mut new_enemy_bolts: Vec<Projectile3D> = Vec::new();

        for i in 0..self.objects.len() {
            if !self.objects[i].alive || self.objects[i].is_static {
                continue;
            }

            if self.objects[i].kind == MeshKind::HoverDrone {
                let phase = self.objects[i].ai_phase;
                let to_player = player_pos - self.objects[i].position;
                let flat_dist = Vector3::new(to_player.x, 0.0, to_player.z).magnitude().max(0.1);
                let dir = Vector3::new(to_player.x / flat_dist, 0.0, to_player.z / flat_dist);
                let orbit = Vector3::new(-dir.z, 0.0, dir.x) * (time * 1.9 + phase).sin();
                let desired_v = (dir * 2.5 + orbit * 2.9).normalize() * 3.8;

                self.objects[i].position.x = (self.objects[i].position.x + desired_v.x * dt).clamp(-5.5, 5.5);
                self.objects[i].position.z = (self.objects[i].position.z + desired_v.z * dt).clamp(-6.2, 2.8);
                self.objects[i].position.y = 2.25 + (time * 3.2 + phase).sin() * 0.35;
                self.objects[i].rotation_deg.y = to_player.x.atan2(to_player.z).to_degrees();
                continue;
            }

            if self.objects[i].kind == MeshKind::TurretTower {
                let to_player = player_pos - self.objects[i].position;
                let target_yaw = to_player.x.atan2(to_player.z).to_degrees();
                self.objects[i].rotation_deg.y = target_yaw;
                self.objects[i].fire_cooldown -= dt;
                if self.objects[i].fire_cooldown <= 0.0 {
                    self.objects[i].fire_cooldown = 1.35;
                    let head_pos = self.objects[i].position + Vector3::new(0.0, 0.82, 0.0);
                    let aim_dir = ((player_pos + Vector3::new(0.0, 0.25, 0.0)) - head_pos).normalize();
                    let muzzle = head_pos + aim_dir * 1.25;
                    new_enemy_bolts.push(Projectile3D {
                        pos: muzzle,
                        vel: aim_dir * 18.5,
                        color: [1.0, 0.22, 0.16],
                        ttl: 2.4,
                        from_enemy: true,
                    });
                    spark_events.push((muzzle, [1.0, 0.30, 0.15], 6));
                }
                continue;
            }

            if self.objects[i].has_gravity {
                self.objects[i].velocity.y -= 20.0 * dt;
            }

            let vel = self.objects[i].velocity;
            self.objects[i].position += vel * dt;

            let pos = self.objects[i].position;
            let on_bridge = pos.x.abs() < 5.6 && (pos.z - (-1.8)).abs() < 1.55 && pos.y >= 0.75;
            let base_ground = if on_bridge { 0.98 } else { 0.0 };

            let min_y = match self.objects[i].kind {
                MeshKind::PlayerMech => base_ground + 1.02,
                MeshKind::PhysicsCrate => base_ground + 0.65 * self.objects[i].scale.y,
                _ => base_ground + 0.5,
            };

            if self.objects[i].position.y < min_y {
                self.objects[i].position.y = min_y;
                if self.objects[i].velocity.y < -2.6 {
                    let bounce_pos = self.objects[i].position - Vector3::new(0.0, 0.5, 0.0);
                    spark_events.push((bounce_pos, [0.35, 0.85, 1.0], 8));
                    self.objects[i].velocity.y = -self.objects[i].velocity.y * 0.44;
                } else {
                    self.objects[i].velocity.y = 0.0;
                }
                self.objects[i].velocity.x *= 0.88;
                self.objects[i].velocity.z *= 0.88;
            }

            for pad_pos in &jump_pads {
                let d_xz = Vector3::new(
                    self.objects[i].position.x - pad_pos.x,
                    0.0,
                    self.objects[i].position.z - pad_pos.z,
                )
                .magnitude();
                if d_xz < 1.15
                    && (self.objects[i].position.y - pad_pos.y).abs() < 1.35
                    && self.objects[i].velocity.y <= 2.0
                {
                    self.objects[i].velocity.y = 12.2;
                    spark_events.push((*pad_pos + Vector3::new(0.0, 0.3, 0.0), [0.15, 1.0, 0.58], 18));
                }
            }
        }

        self.projectiles.extend(new_enemy_bolts);
        for (pos, col, count) in spark_events {
            self.spawn_spark_burst(pos, col, count);
        }

        for i in 0..self.objects.len() {
            if self.objects[i].kind == MeshKind::PlasmaOrb
                && self.objects[i].alive
                && (self.objects[i].position - player_pos).magnitude() < 1.45
            {
                let orb_pos = self.objects[i].position;
                let orb_name = self.objects[i].name.clone();
                self.objects[i].alive = false;
                self.score += 100;
                self.player_hp = (self.player_hp + 15.0).min(100.0);
                self.spawn_spark_burst(orb_pos, [1.0, 0.88, 0.22], 20);
                self.log(format!("[PICKUP] Collected '{}' (+100 PTS)", orb_name));
            }
        }

        let mut remaining_proj = Vec::new();
        let old_projs = std::mem::take(&mut self.projectiles);
        for mut proj in old_projs {
            proj.pos += proj.vel * dt;
            proj.ttl -= dt;
            if proj.ttl <= 0.0 {
                continue;
            }

            if proj.from_enemy {
                if (proj.pos - player_pos).magnitude() < 0.95 {
                    self.player_hp = (self.player_hp - 6.0).max(25.0);
                    self.spawn_spark_burst(proj.pos, [1.0, 0.25, 0.18], 10);
                    continue;
                }
                remaining_proj.push(proj);
                continue;
            }

            let mut hit = false;
            for i in 0..self.objects.len() {
                if !self.objects[i].alive {
                    continue;
                }
                if matches!(
                    self.objects[i].kind,
                    MeshKind::HoverDrone | MeshKind::TurretTower | MeshKind::PhysicsCrate
                ) {
                    let (bmin, bmax) = self.objects[i].world_aabb();
                    if proj.pos.x >= bmin.x - 0.28
                        && proj.pos.x <= bmax.x + 0.28
                        && proj.pos.y >= bmin.y - 0.28
                        && proj.pos.y <= bmax.y + 0.28
                        && proj.pos.z >= bmin.z - 0.28
                        && proj.pos.z <= bmax.z + 0.28
                    {
                        self.objects[i].hp -= 35.0;
                        let knock = proj.vel.normalize() * 4.5 + Vector3::new(0.0, 2.2, 0.0);
                        if self.objects[i].kind == MeshKind::PhysicsCrate {
                            self.objects[i].velocity += knock;
                        }
                        let hit_pos = proj.pos;
                        self.hit_marker_timer = 0.22;
                        self.spawn_spark_burst(hit_pos, [1.0, 0.55, 0.15], 14);
                        if self.objects[i].hp <= 0.0 {
                            let dead_pos = self.objects[i].position;
                            let dead_name = self.objects[i].name.clone();
                            let dead_kind = self.objects[i].kind;
                            self.objects[i].alive = false;
                            if matches!(dead_kind, MeshKind::HoverDrone | MeshKind::TurretTower) {
                                self.enemies_defeated += 1;
                                self.score += 150;
                            } else {
                                self.score += 50;
                            }
                            self.spawn_spark_burst(dead_pos, [1.0, 0.30, 0.18], 32);
                            self.log(format!("[COMBAT] Destroyed '{}' (+150 PTS)!", dead_name));
                        }
                        hit = true;
                        break;
                    }
                }
            }
            if !hit {
                remaining_proj.push(proj);
            }
        }
        self.projectiles = remaining_proj;

        for p in &mut self.particles {
            p.vel.y -= 9.8 * dt;
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    pub(crate) fn build_vertex_stream(&self, time: f32) -> Vec<Vertex3D> {
        let mut verts = Vec::with_capacity(65_536);

        for obj in &self.objects {
            let is_sel = !self.play_mode && self.selected_id == Some(obj.id);
            append_scene_object(&mut verts, obj, is_sel, time);
        }

        for proj in &self.projectiles {
            append_sphere(
                &mut verts,
                proj.pos,
                Vector3::new(0.16, 0.16, 0.16),
                8,
                12,
                proj.color,
                [0.1, 0.08, 2.8, MAT_CIRCUIT],
            );
        }

        for part in &self.particles {
            let s = part.size * (part.life / part.max_life).clamp(0.15, 1.0);
            append_box(
                &mut verts,
                part.pos,
                Vector3::new(s, s, s),
                time * 6.0,
                part.color,
                [0.1, 0.1, 2.4, MAT_CIRCUIT],
            );
        }

        if !self.play_mode
            && let Some(sel_id) = self.selected_id
            && let Some(sel) = self.objects.iter().find(|o| o.id == sel_id && o.alive)
        {
            let cam_dist = (self.camera_eye() - sel.position).magnitude();
            append_transform_gizmo(
                &mut verts,
                sel.position,
                self.gizmo_mode,
                self.active_gizmo_axis,
                cam_dist,
            );
        }

        verts
    }

    pub(crate) fn build_uniform(&self, width: f32, height: f32, time: f32) -> SceneUniform {
        let aspect = if self.viewport_aspect > 0.2 {
            self.viewport_aspect
        } else {
            (width / height.max(1.0)).max(0.2)
        };
        let (vp, inv_vp) = self.view_proj_matrices(aspect);
        let eye = self.camera_eye();
        let sun = self.sun_direction();
        let light_vp = build_light_view_proj(sun);

        let mut point_lights = [[0.0_f32; 4]; 8];
        let mut light_slot = 0usize;

        if let Some(core) = self
            .objects
            .iter()
            .find(|o| o.kind == MeshKind::EnergyCore && o.alive)
        {
            point_lights[light_slot * 2] = [core.position.x, core.position.y, core.position.z, 15.0];
            point_lights[light_slot * 2 + 1] = [0.12, 0.90, 1.0, 2.8];
            light_slot += 1;
        }
        if let Some(pad) = self
            .objects
            .iter()
            .find(|o| o.kind == MeshKind::JumpPad && o.alive)
            && light_slot < 4
        {
            point_lights[light_slot * 2] = [pad.position.x, pad.position.y + 0.5, pad.position.z, 9.5];
            point_lights[light_slot * 2 + 1] = [0.12, 0.98, 0.56, 2.2];
            light_slot += 1;
        }
        for proj in self.projectiles.iter().take(2) {
            if light_slot < 4 {
                point_lights[light_slot * 2] = [proj.pos.x, proj.pos.y, proj.pos.z, 8.5];
                point_lights[light_slot * 2 + 1] = [proj.color[0], proj.color[1], proj.color[2], 3.0];
                light_slot += 1;
            }
        }
        for orb in self
            .objects
            .iter()
            .filter(|o| o.kind == MeshKind::PlasmaOrb && o.alive)
        {
            if light_slot < 4 {
                point_lights[light_slot * 2] = [orb.position.x, orb.position.y, orb.position.z, 7.5];
                point_lights[light_slot * 2 + 1] = [1.0, 0.84, 0.20, 2.0];
                light_slot += 1;
            }
        }

        let total_hostiles = 4.0_f32;
        let wave_progress = (self.enemies_defeated as f32 / total_hostiles).clamp(0.0, 1.0);

        SceneUniform {
            view_proj: mat4_to_array(vp),
            inv_view_proj: mat4_to_array(inv_vp),
            light_view_proj: mat4_to_array(light_vp),
            camera_pos: [eye.x, eye.y, eye.z, time],
            sun_dir: [sun.x, sun.y, sun.z, self.sun_intensity],
            viewport: [
                width,
                height,
                if self.play_mode { 1.0 } else { 0.0 },
                if self.show_grid { 1.0 } else { 0.0 },
            ],
            shadow_params: [
                1.0 / (SHADOW_MAP_SIZE as f32),
                0.022,
                0.92,
                self.shader_debug_view as f32,
            ],
            hud_params: [
                (self.player_hp / 100.0).clamp(0.0, 1.0),
                self.weapon_heat.clamp(0.0, 1.0),
                (self.hit_marker_timer / 0.22).clamp(0.0, 1.0),
                wave_progress,
            ],
            point_lights,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_play_mode_prefab_and_step_advance_cleanly() {
        let mut state = Metatopia3DEngineState::new();
        let initial_count = state.objects.len();
        state.spawn_prefab(MeshKind::PhysicsCrate);
        assert_eq!(state.objects.len(), initial_count + 1);

        state.start_play_mode();
        assert!(state.play_mode);

        let held = [false; 10];
        state.step_physics_and_gameplay(1.0 / 60.0, 0.5, &held);
        let verts = state.build_vertex_stream(0.5);
        assert!(!verts.is_empty());
        let uniform = state.build_uniform(1280.0, 720.0, 0.5);
        assert_eq!(uniform.viewport[0], 1280.0);

        state.stop_play_mode();
        assert!(!state.play_mode);
    }
}
