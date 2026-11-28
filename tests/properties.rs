//! Property-based tests: invariants that must hold for *every* input in a range, not just the
//! hand-picked cases in the unit tests. proptest shrinks any failure to a minimal counterexample.

use cgmath::{Deg, InnerSpace, Matrix4, Point3, Vector3};
use metatopia_engine::manifold::{Chart, ChartId, GeometryType, LocalCoordinate, Portal, PortalId};
use metatopia_engine::photonics::{PhotonicsConfig, PhotonicsSimulator};
use metatopia_engine::physics::{GravityField, PhysicsWorld, RigidBody};
use metatopia_engine::relativity::KerrBlackHole;
use proptest::prelude::*;

fn coord() -> impl Strategy<Value = f32> {
    -50.0f32..50.0
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Crossing a portal and then its reverse returns every point and direction unchanged.
    #[test]
    fn portal_reverse_round_trips(
        yaw in -180.0f32..180.0,
        from in (coord(), coord(), coord()),
        to in (coord(), coord(), coord()),
        p in (coord(), coord(), coord()),
        v in (-1.0f32..1.0, -1.0f32..1.0, -1.0f32..1.0),
    ) {
        let portal = Portal::new(
            PortalId(0),
            ChartId(0),
            ChartId(1),
            Point3::new(from.0, from.1, from.2),
            Point3::new(to.0, to.1, to.2),
            Matrix4::from_angle_y(Deg(yaw)),
        );
        let back = portal.create_reverse(PortalId(1));
        let pt = Point3::new(p.0, p.1, p.2);
        prop_assert!((back.transform_point(portal.transform_point(pt)) - pt).magnitude() < 1e-3);
        let dir = Vector3::new(v.0, v.1, v.2);
        let mapped = portal.transform_vector(dir);
        // Rotation portals are isometries: lengths are preserved
        prop_assert!((mapped.magnitude() - dir.magnitude()).abs() < 1e-4);
        prop_assert!((back.transform_vector(mapped) - dir).magnitude() < 1e-4);
    }

    /// r+ and r- are the roots of r^2 - 2Mr + a^2; the static limit lies between r+ and 2M.
    #[test]
    fn kerr_horizon_and_ergosphere_ordering(
        mass in 0.1f32..10.0,
        spin in 0.0f32..0.998,
        sin_theta in 0.0f32..1.0,
    ) {
        let bh = KerrBlackHole::new(Point3::new(0.0, 0.0, 0.0), mass, spin);
        let (rp, rm) = (bh.outer_horizon(), bh.inner_horizon());
        let tol = 1e-4 * mass.max(1.0);
        prop_assert!((rp + rm - 2.0 * mass).abs() < tol);
        prop_assert!((rp * rm - spin * spin * mass * mass).abs() < tol * mass);
        let ergo = bh.ergosphere_radius(sin_theta);
        prop_assert!(ergo >= rp - tol && ergo <= 2.0 * mass + tol);
        // Prograde orbits can sit closer than retrograde ones; both lie outside the horizon
        let (pro, retro) = (bh.isco_radius(true), bh.isco_radius(false));
        prop_assert!(pro <= retro + tol);
        prop_assert!(pro > rp);
        // Penrose single-split bound (sqrt2-1)/2; never exceeds the total extractable energy
        let eta = bh.penrose_max_efficiency();
        prop_assert!((0.0..0.20711).contains(&eta));
        prop_assert!(eta <= bh.extractable_energy_fraction() + 1e-6);
        prop_assert!(bh.extractable_energy_fraction() < 0.29290);
    }

    /// Frame-dragging drift is a rotation about the spin axis: radius and height are preserved.
    #[test]
    fn kerr_zamo_drift_preserves_radius_and_height(
        spin in 0.0f32..0.998,
        p in (2.5f32..20.0, -5.0f32..5.0, 2.5f32..20.0),
        dt in 0.0f32..0.5,
    ) {
        let bh = KerrBlackHole::new(Point3::new(1.0, -2.0, 3.0), 1.0, spin);
        let pos = Point3::new(1.0 + p.0, -2.0 + p.1, 3.0 + p.2);
        let moved = bh.zamo_drift(pos, dt);
        prop_assert!((bh.spherical(moved).0 - bh.spherical(pos).0).abs() < 1e-3);
        prop_assert!((moved.y - pos.y).abs() < 1e-6);
    }

    /// Periodic charts wrap any position into their [-10, 10]^3 cell; only the Klein bottle may flip parity.
    #[test]
    fn periodic_wrap_lands_in_cell(
        klein in any::<bool>(),
        p in (-95.0f32..95.0, -95.0f32..95.0, -95.0f32..95.0),
    ) {
        let geometry = if klein { GeometryType::KleinBottle } else { GeometryType::Torus };
        let chart = Chart::new(ChartId(1), geometry);
        let (wrapped, vel, parity) =
            chart.wrap_coordinates_with_parity(LocalCoordinate::new(p.0, p.1, p.2), Vector3::new(1.0, 0.0, 0.0));
        let w = wrapped.0;
        for c in [w.x, w.y, w.z] {
            prop_assert!((-10.0 - 1e-3..=10.0 + 1e-3).contains(&c), "{c} outside the fundamental cell");
        }
        prop_assert!(parity == 1 || parity == -1);
        if !klein {
            prop_assert_eq!(parity, 1);
        }
        prop_assert!((vel.x - parity as f32).abs() < 1e-6);
    }

    /// Head-on elastic collisions between equal spheres conserve momentum and kinetic energy.
    #[test]
    fn elastic_collision_conserves_momentum_and_energy(
        v1 in 0.5f32..6.0,
        v2 in -6.0f32..-0.5,
        mass in 0.5f32..5.0,
    ) {
        let mut world = PhysicsWorld::new();
        world.floor_y = None;
        world.gravity = GravityField::Constant(Vector3::new(0.0, 0.0, 0.0));
        let mut a = RigidBody::new_sphere(0, Vector3::new(-0.9, 0.0, 0.0), 0.5, mass);
        a.vel = Vector3::new(v1, 0.0, 0.0);
        let mut b = RigidBody::new_sphere(1, Vector3::new(0.0, 0.0, 0.0), 0.5, mass);
        b.vel = Vector3::new(v2, 0.0, 0.0);
        for body in [&mut a, &mut b] {
            body.restitution = 1.0;
            body.linear_damping = 0.0;
        }
        let (ia, ib) = (world.add_body(a), world.add_body(b));
        let momentum = |w: &PhysicsWorld| w.bodies[ia].mass * w.bodies[ia].vel + w.bodies[ib].mass * w.bodies[ib].vel;
        let energy = |w: &PhysicsWorld| {
            0.5 * w.bodies[ia].mass * w.bodies[ia].vel.magnitude2() + 0.5 * w.bodies[ib].mass * w.bodies[ib].vel.magnitude2()
        };
        let (p0, e0) = (momentum(&world), energy(&world));
        world.step(0.01);
        prop_assert!((momentum(&world) - p0).magnitude() < 1e-3 * p0.magnitude().max(1.0));
        prop_assert!((energy(&world) - e0).abs() < 1e-3 * e0.max(1.0));
    }

    /// A passive optical link never delivers more bandwidth than it carries, at any die temperature.
    #[test]
    fn photonics_link_is_passive(die_c in -20.0f32..120.0, lock in any::<bool>()) {
        let sim = PhotonicsSimulator::new(PhotonicsConfig {
            die_temperature_c: die_c,
            auto_thermal_lock: lock,
            ..Default::default()
        });
        let m = &sim.metrics;
        prop_assert!(m.resonance_transmission_factor >= 0.0 && m.resonance_transmission_factor <= 1.0 + 1e-6);
        prop_assert!(m.optical_effective_bandwidth_tbps <= m.optical_raw_bandwidth_tbps + 1e-4);
    }
}
