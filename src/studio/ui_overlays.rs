use super::state::Metatopia3DEngineState;
use super::types::MeshKind;
use cgmath::{InnerSpace, Vector3};
use egui::{Color32, Context, FontId, Pos2, Rect, Rounding, Stroke, Vec2};

pub(crate) fn draw_3d_viewport_overlays(
    ctx: &Context,
    state: &mut Metatopia3DEngineState,
    viewport_rect: Rect,
    time: f32,
) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("viewport_3d_overlays"),
    ));

    // 1. Top-Left 3D Viewport Status Pill
    let pill_rect = Rect::from_min_size(
        Pos2::new(viewport_rect.left() + 14.0, viewport_rect.top() + 12.0),
        Vec2::new(430.0, 28.0),
    );
    painter.rect(
        pill_rect,
        Rounding::same(6.0),
        Color32::from_rgba_unmultiplied(11, 15, 24, 215),
        Stroke::new(1.0_f32, Color32::from_rgb(38, 62, 95)),
    );
    let debug_name = match state.shader_debug_view {
        1 => "SHADER VIEW: WORLD NORMALS",
        2 => "SHADER VIEW: METALLIC / ROUGHNESS",
        3 => "SHADER VIEW: 2048x2048 PCF SHADOW MAP",
        _ => "LIT PBR + 2048 PCF SHADOWS",
    };
    let pill_text = format!(
        "PERSP {:.0}°   |   {}   |   ENTITIES: {}",
        state.cam_fov_deg,
        debug_name,
        state.objects.iter().filter(|o| o.alive).count()
    );
    painter.text(
        Pos2::new(pill_rect.left() + 12.0, pill_rect.center().y),
        egui::Align2::LEFT_CENTER,
        pill_text,
        FontId::monospace(11.0),
        Color32::from_rgb(155, 215, 255),
    );

    // 2. Top-Right 3D Orientation Compass Gizmo (X / Y / Z Camera Axes)
    let compass_center = Pos2::new(viewport_rect.right() - 56.0, viewport_rect.top() + 54.0);
    let compass_r = 36.0;
    painter.circle(
        compass_center,
        compass_r + 6.0,
        Color32::from_rgba_unmultiplied(11, 15, 24, 205),
        Stroke::new(1.0_f32, Color32::from_rgb(42, 64, 96)),
    );

    let eye = state.camera_eye();
    let fwd = (state.cam_target - eye).normalize();
    let right = fwd.cross(Vector3::new(0.0, 1.0, 0.0)).normalize();
    let up = right.cross(fwd).normalize();

    let mut axes = [
        ("X", Vector3::new(1.0, 0.0, 0.0), Color32::from_rgb(250, 68, 78)),
        ("Y", Vector3::new(0.0, 1.0, 0.0), Color32::from_rgb(65, 238, 105)),
        ("Z", Vector3::new(0.0, 0.0, 1.0), Color32::from_rgb(68, 150, 255)),
    ];
    axes.sort_by(|a, b| {
        a.1.dot(fwd)
            .partial_cmp(&b.1.dot(fwd))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (label, axis_vec, col) in axes {
        let sx = axis_vec.dot(right);
        let sy = -axis_vec.dot(up);
        let end_pt = Pos2::new(
            compass_center.x + sx * compass_r * 0.78,
            compass_center.y + sy * compass_r * 0.78,
        );
        painter.line_segment([compass_center, end_pt], Stroke::new(2.6_f32, col));
        painter.circle_filled(end_pt, 6.5, col);
        painter.text(
            end_pt,
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.5),
            Color32::from_rgb(10, 14, 20),
        );
    }

    // 3. Play Mode Tactical HUD (Crosshair + Hit-Marker + Radar + Hull/Heat Bars)
    if state.play_mode {
        let center = viewport_rect.center();

        let spread = 9.0 + state.weapon_heat * 14.0;
        let reticle_col = Color32::from_rgba_unmultiplied(80, 235, 255, 220);
        painter.circle_stroke(
            center,
            spread + 5.0,
            Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(60, 190, 255, 110)),
        );
        painter.line_segment(
            [
                Pos2::new(center.x - spread - 9.0, center.y),
                Pos2::new(center.x - spread, center.y),
            ],
            Stroke::new(2.0_f32, reticle_col),
        );
        painter.line_segment(
            [
                Pos2::new(center.x + spread, center.y),
                Pos2::new(center.x + spread + 9.0, center.y),
            ],
            Stroke::new(2.0_f32, reticle_col),
        );
        painter.line_segment(
            [
                Pos2::new(center.x, center.y - spread - 9.0),
                Pos2::new(center.x, center.y - spread),
            ],
            Stroke::new(2.0_f32, reticle_col),
        );
        painter.line_segment(
            [
                Pos2::new(center.x, center.y + spread),
                Pos2::new(center.x, center.y + spread + 9.0),
            ],
            Stroke::new(2.0_f32, reticle_col),
        );
        painter.circle_filled(center, 2.2, Color32::from_rgb(255, 240, 160));

        if state.hit_marker_timer > 0.0 {
            let alpha = ((state.hit_marker_timer / 0.22) * 255.0).clamp(0.0, 255.0) as u8;
            let hit_col = Color32::from_rgba_unmultiplied(255, 210, 55, alpha);
            let d1 = 6.0;
            let d2 = 16.0;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                painter.line_segment(
                    [
                        Pos2::new(center.x + sx * d1, center.y + sy * d1),
                        Pos2::new(center.x + sx * d2, center.y + sy * d2),
                    ],
                    Stroke::new(2.8_f32, hit_col),
                );
            }
        }

        let hostiles_remaining = state
            .objects
            .iter()
            .filter(|o| o.alive && matches!(o.kind, MeshKind::HoverDrone | MeshKind::TurretTower))
            .count();
        let top_banner = Rect::from_center_size(
            Pos2::new(viewport_rect.center().x, viewport_rect.top() + 60.0),
            Vec2::new(470.0, 34.0),
        );
        painter.rect(
            top_banner,
            Rounding::same(7.0),
            Color32::from_rgba_unmultiplied(10, 18, 28, 230),
            Stroke::new(
                1.5_f32,
                if hostiles_remaining == 0 {
                    Color32::from_rgb(50, 240, 130)
                } else {
                    Color32::from_rgb(55, 195, 255)
                },
            ),
        );
        let status_txt = if hostiles_remaining == 0 {
            format!(
                "★ SECTOR CLEARED ★   |   SCORE: {:06}   |   HOSTILES ELIMINATED: 4/4",
                state.score
            )
        } else {
            format!(
                "PLAY MODE ACTIVE   |   SCORE: {:06}   |   HOSTILES REMAINING: {}",
                state.score, hostiles_remaining
            )
        };
        painter.text(
            top_banner.center(),
            egui::Align2::CENTER_CENTER,
            status_txt,
            FontId::monospace(12.5),
            if hostiles_remaining == 0 {
                Color32::from_rgb(90, 255, 155)
            } else {
                Color32::from_rgb(220, 245, 255)
            },
        );

        let radar_r = 56.0;
        let radar_center = Pos2::new(
            viewport_rect.left() + radar_r + 18.0,
            viewport_rect.bottom() - radar_r - 18.0,
        );
        painter.circle(
            radar_center,
            radar_r,
            Color32::from_rgba_unmultiplied(8, 16, 26, 225),
            Stroke::new(1.8_f32, Color32::from_rgb(48, 165, 230)),
        );
        painter.circle_stroke(
            radar_center,
            radar_r * 0.66,
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(48, 145, 200, 90)),
        );
        painter.circle_stroke(
            radar_center,
            radar_r * 0.33,
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(48, 145, 200, 90)),
        );

        let sweep_a = time * 2.6;
        let sweep_end = Pos2::new(
            radar_center.x + sweep_a.cos() * radar_r,
            radar_center.y + sweep_a.sin() * radar_r,
        );
        painter.line_segment(
            [radar_center, sweep_end],
            Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(70, 245, 180, 180)),
        );

        let player_pos = state
            .objects
            .iter()
            .find(|o| o.kind == MeshKind::PlayerMech && o.alive)
            .map(|o| o.position)
            .unwrap_or(Vector3::new(0.0, 0.0, 0.0));

        for obj in &state.objects {
            if !obj.alive
                || matches!(
                    obj.kind,
                    MeshKind::ArenaFloor
                        | MeshKind::WaterPool
                        | MeshKind::SuspensionBridge
                        | MeshKind::PlayerMech
                )
            {
                continue;
            }
            let rel = obj.position - player_pos;
            let bx = (rel.x / 18.0).clamp(-0.92, 0.92) * radar_r;
            let bz = (rel.z / 18.0).clamp(-0.92, 0.92) * radar_r;
            let blip_pos = Pos2::new(radar_center.x + bx, radar_center.y + bz);
            let (blip_col, blip_r) = match obj.kind {
                MeshKind::HoverDrone => (Color32::from_rgb(255, 68, 82), 4.2),
                MeshKind::TurretTower => (Color32::from_rgb(255, 145, 40), 4.8),
                MeshKind::EnergyCore | MeshKind::PlasmaOrb => (Color32::from_rgb(255, 225, 65), 3.6),
                MeshKind::JumpPad => (Color32::from_rgb(65, 250, 145), 3.8),
                _ => (Color32::from_rgb(90, 175, 255), 2.8),
            };
            painter.circle_filled(blip_pos, blip_r, blip_col);
        }
        painter.circle_filled(radar_center, 4.2, Color32::from_rgb(80, 240, 255));

        let hud_box = Rect::from_center_size(
            Pos2::new(viewport_rect.center().x, viewport_rect.bottom() - 34.0),
            Vec2::new(340.0, 44.0),
        );
        painter.rect(
            hud_box,
            Rounding::same(7.0),
            Color32::from_rgba_unmultiplied(10, 16, 26, 220),
            Stroke::new(1.2_f32, Color32::from_rgb(44, 78, 118)),
        );

        let hp_bar_bg = Rect::from_min_size(
            Pos2::new(hud_box.left() + 14.0, hud_box.top() + 8.0),
            Vec2::new(200.0, 11.0),
        );
        let hp_fill = Rect::from_min_size(
            hp_bar_bg.min,
            Vec2::new(200.0 * (state.player_hp / 100.0).clamp(0.0, 1.0), 11.0),
        );
        painter.rect_filled(hp_bar_bg, Rounding::same(3.0), Color32::from_rgb(24, 34, 48));
        painter.rect_filled(hp_fill, Rounding::same(3.0), Color32::from_rgb(45, 225, 135));
        painter.text(
            Pos2::new(hp_bar_bg.right() + 10.0, hp_bar_bg.center().y),
            egui::Align2::LEFT_CENTER,
            format!("HULL {:3.0}%", state.player_hp),
            FontId::monospace(10.5),
            Color32::from_rgb(130, 245, 185),
        );

        let heat_bar_bg = Rect::from_min_size(
            Pos2::new(hud_box.left() + 14.0, hud_box.top() + 24.0),
            Vec2::new(200.0, 9.0),
        );
        let heat_fill = Rect::from_min_size(
            heat_bar_bg.min,
            Vec2::new(200.0 * state.weapon_heat.clamp(0.0, 1.0), 9.0),
        );
        painter.rect_filled(heat_bar_bg, Rounding::same(3.0), Color32::from_rgb(24, 34, 48));
        painter.rect_filled(heat_fill, Rounding::same(3.0), Color32::from_rgb(255, 145, 45));
        painter.text(
            Pos2::new(heat_bar_bg.right() + 10.0, heat_bar_bg.center().y),
            egui::Align2::LEFT_CENTER,
            format!("PLASMA {:2.0}%", state.weapon_heat * 100.0),
            FontId::monospace(10.5),
            Color32::from_rgb(255, 185, 95),
        );
    }

    // 4. YouTube Broadcast Chapter Lower-Third Overlay
    if state.show_youtube_overlay {
        let card_w = 560.0_f32.min(viewport_rect.width() - 32.0);
        let card_h = 56.0;
        let y_offset = if state.play_mode { 92.0 } else { 16.0 };
        let card_rect = Rect::from_min_size(
            Pos2::new(
                viewport_rect.left() + 16.0,
                viewport_rect.bottom() - card_h - y_offset,
            ),
            Vec2::new(card_w, card_h),
        );
        painter.rect(
            card_rect,
            Rounding::same(8.0),
            Color32::from_rgba_unmultiplied(9, 13, 22, 232),
            Stroke::new(1.4_f32, Color32::from_rgb(48, 175, 245)),
        );
        let accent = Rect::from_min_size(card_rect.min, Vec2::new(5.0, card_h));
        painter.rect_filled(accent, Rounding::same(4.0), Color32::from_rgb(45, 215, 255));

        painter.text(
            Pos2::new(card_rect.left() + 16.0, card_rect.top() + 17.0),
            egui::Align2::LEFT_CENTER,
            &state.showcase_chapter_title,
            FontId::proportional(14.5),
            Color32::from_rgb(240, 250, 255),
        );
        painter.text(
            Pos2::new(card_rect.left() + 16.0, card_rect.top() + 37.0),
            egui::Align2::LEFT_CENTER,
            &state.showcase_chapter_subtitle,
            FontId::monospace(10.8),
            Color32::from_rgb(125, 205, 250),
        );

        let prog_bg = Rect::from_min_size(
            Pos2::new(card_rect.left() + 8.0, card_rect.bottom() - 4.0),
            Vec2::new(card_w - 16.0, 2.5),
        );
        let prog_fg = Rect::from_min_size(
            prog_bg.min,
            Vec2::new((card_w - 16.0) * state.showcase_progress.clamp(0.0, 1.0), 2.5),
        );
        painter.rect_filled(prog_bg, Rounding::same(1.0), Color32::from_rgb(28, 42, 62));
        painter.rect_filled(prog_fg, Rounding::same(1.0), Color32::from_rgb(55, 225, 255));
    }
}
