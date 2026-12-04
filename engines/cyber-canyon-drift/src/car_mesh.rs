use glam::{Mat4, Vec3};
use spielcade_engine::mesh::{build_cylinder, build_monolith_box, build_tapered_prism, MeshData};

pub struct CyberCarMeshes {
    pub chassis: MeshData,
    pub canopy: MeshData,
    pub neon_trim: MeshData,
    pub tail_bar: MeshData,
    pub nitro_flames: MeshData,
    pub wheel: MeshData,
    pub ghost_hull: MeshData,
}

/// Sculpted low-slung cyberpunk drift hyper-coupe ("VX-09 Obsidian Viper")
/// Car local space: +Z = forward nose, +Y = up, +X = right.
pub fn build_cyber_car_meshes() -> CyberCarMeshes {
    // 1. Sculpted widebody obsidian-titanium chassis + flared fenders + GT rear wing
    let mut chassis = MeshData::default();

    // Lower aerodynamic floorpan & diffuser tub
    chassis.push_transformed(
        &build_tapered_prism(1.04, 0.98, 0.34, 2.38, 2.24, -0.05),
        Mat4::from_translation(Vec3::new(0.0, 0.24, 0.0)),
    );
    // Sloped wedge nose / hood
    chassis.push_transformed(
        &build_tapered_prism(0.94, 0.72, 0.28, 1.35, 0.85, -0.45),
        Mat4::from_translation(Vec3::new(0.0, 0.56, 0.85)),
    );
    // Sculpted rear engine deck & fastback haunches
    chassis.push_transformed(
        &build_tapered_prism(1.02, 0.86, 0.34, 1.05, 0.82, 0.12),
        Mat4::from_translation(Vec3::new(0.0, 0.56, -1.18)),
    );
    // Widebody wheel arch haunches (FL, FR, RL, RR)
    let arch = build_tapered_prism(0.24, 0.16, 0.34, 0.58, 0.38, 0.0);
    for &(sx, sz) in &[(-0.96, 1.38), (0.96, 1.38), (-1.02, -1.36), (1.02, -1.36)] {
        chassis.push_transformed(&arch, Mat4::from_translation(Vec3::new(sx, 0.44, sz)));
    }
    // Front carbon splitter lip
    chassis.push_transformed(
        &build_monolith_box(1.06, 0.05, 0.32),
        Mat4::from_translation(Vec3::new(0.0, 0.20, 2.28)),
    );
    // GT Swan-neck rear drift spoiler (twin uprights + wing blade + endplates)
    let strut = build_monolith_box(0.05, 0.34, 0.18);
    chassis.push_transformed(&strut, Mat4::from_translation(Vec3::new(-0.52, 1.04, -2.02)));
    chassis.push_transformed(&strut, Mat4::from_translation(Vec3::new(0.52, 1.04, -2.02)));
    chassis.push_transformed(
        &build_monolith_box(1.16, 0.055, 0.28),
        Mat4::from_translation(Vec3::new(0.0, 1.36, -2.14)),
    );
    let endplate = build_monolith_box(0.035, 0.18, 0.34);
    chassis.push_transformed(&endplate, Mat4::from_translation(Vec3::new(-1.16, 1.34, -2.14)));
    chassis.push_transformed(&endplate, Mat4::from_translation(Vec3::new(1.16, 1.34, -2.14)));

    // 2. Dark fighter-jet wrap-around cockpit canopy glass
    let mut canopy = MeshData::default();
    canopy.push_transformed(
        &build_tapered_prism(0.76, 0.56, 0.42, 1.18, 0.62, -0.22),
        Mat4::from_translation(Vec3::new(0.0, 0.80, -0.08)),
    );

    // 3. Electric Cyan laser DRL headlight blades & underbody side-skirt neon strips
    let mut neon_trim = MeshData::default();
    let drl = build_monolith_box(0.32, 0.045, 0.12);
    neon_trim.push_transformed(&drl, Mat4::from_translation(Vec3::new(-0.66, 0.52, 2.34)));
    neon_trim.push_transformed(&drl, Mat4::from_translation(Vec3::new(0.66, 0.52, 2.34)));
    let skirt = build_monolith_box(0.04, 0.045, 1.25);
    neon_trim.push_transformed(&skirt, Mat4::from_translation(Vec3::new(-1.05, 0.22, 0.0)));
    neon_trim.push_transformed(&skirt, Mat4::from_translation(Vec3::new(1.05, 0.22, 0.0)));

    // 4. Full-width crimson/plasma rear lightbar
    let mut tail_bar = MeshData::default();
    tail_bar.push_transformed(
        &build_monolith_box(0.92, 0.075, 0.08),
        Mat4::from_translation(Vec3::new(0.0, 0.68, -2.35)),
    );

    // 5. Twin tapered plasma nitro exhaust cones (visible & scaled dynamically during Nitro/Drift)
    let mut nitro_flames = MeshData::default();
    let cone = build_tapered_prism(0.11, 0.03, 0.11, 0.68, 0.12, -0.42);
    nitro_flames.push_transformed(&cone, Mat4::from_translation(Vec3::new(-0.34, 0.34, -2.85)));
    nitro_flames.push_transformed(&cone, Mat4::from_translation(Vec3::new(0.34, 0.34, -2.85)));

    // 6. Low-profile wide drift wheel (tire + recessed rim)
    let wheel = build_cylinder(0.38, 0.34, 20, true);

    // 7. Single-draw-call holographic Ghost Rival silhouette (chassis + canopy merged)
    let mut ghost_hull = chassis.clone();
    ghost_hull.push_transformed(&canopy, Mat4::IDENTITY);

    CyberCarMeshes {
        chassis,
        canopy,
        neon_trim,
        tail_bar,
        nitro_flames,
        wheel,
        ghost_hull,
    }
}
