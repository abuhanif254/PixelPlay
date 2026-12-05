use glam::{Mat4, Quat, Vec3};
use spielcade_engine::mesh::{build_cylinder, build_monolith_box, build_tapered_prism, MeshData, PbrVertex};

pub struct CyberCarMeshes {
    pub chassis: MeshData,
    pub canopy: MeshData,
    pub carbon_aero: MeshData,
    pub active_wing: MeshData,
    pub brake_disc: MeshData,
    pub neon_trim: MeshData,
    pub tail_bar: MeshData,
    pub nitro_flames: MeshData,
    pub tire: MeshData,
    pub rim: MeshData,
    pub ghost_hull: MeshData,
}

/// Evaluates the smooth aerodynamic body cross-section of the VX-09 Obsidian Viper Mk.II
/// at longitudinal coordinate `z` in `[-2.38, +2.44]` (+Z = nose, -Z = tail).
/// Returns `(half_width, belt_y, deck_y, floor_y, fender_flare)`.
fn hypercar_station(t: f32) -> (f32, f32, f32, f32, f32) {
    // t = 0.0 at rear bumper (-2.38), t = 1.0 at nose tip (+2.44)
    let z = -2.38 + t * 4.82;

    // Coke-bottle widebody silhouette: flared muscular rear haunches, sculpted waist, flared front fenders, tapered nose
    let rear_haunch = (-(z + 1.32).powi(2) / 0.55).exp() * 0.24;
    let front_haunch = (-(z - 1.32).powi(2) / 0.45).exp() * 0.16;
    let waist_pinch = (-(z - 0.05).powi(2) / 0.42).exp() * 0.10;
    let nose_taper = if t > 0.72 {
        let u = (t - 0.72) / 0.28;
        1.0 - 0.34 * u * u
    } else if t < 0.10 {
        let u = (0.10 - t) / 0.10;
        1.0 - 0.12 * u * u
    } else {
        1.0
    };
    let half_w = ((0.94 + rear_haunch + front_haunch - waist_pinch) * nose_taper).clamp(0.58, 1.15);

    // Sculpted wedge deck height: low razor nose sweeping up into rear engine louvers
    let deck_y = if t > 0.55 {
        let u = (t - 0.55) / 0.45; // 0 at windshield base, 1 at nose tip
        0.82 - 0.46 * u.powf(1.35) + front_haunch * 0.42
    } else {
        let u = t / 0.55; // 0 at rear tail, 1 at windshield base
        0.88 - 0.06 * (1.0 - u) + rear_haunch * 0.36
    };

    let belt_y = deck_y - 0.16;
    let floor_y = if t < 0.14 {
        // Upswept rear Venturi diffuser clearance
        0.19 + ((0.14 - t) / 0.14) * 0.16
    } else if t > 0.90 {
        0.18 + ((t - 0.90) / 0.10) * 0.07
    } else {
        0.19
    };

    let fender_flare = rear_haunch + front_haunch;
    (half_w, belt_y, deck_y, floor_y, fender_flare)
}

/// Builds a smooth, continuous curved hypercar body lofted across 28 longitudinal stations
/// with area-weighted smooth vertex normals so reflections glide seamlessly across clearcoat paint.
fn build_sculpted_hypercar_body() -> MeshData {
    let z_stations = 28usize;
    let ring_pts = 18usize; // closed cross-section loop around body

    let mut positions: Vec<Vec3> = Vec::with_capacity((z_stations + 1) * ring_pts);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity((z_stations + 1) * ring_pts);
    let mut aos: Vec<f32> = Vec::with_capacity((z_stations + 1) * ring_pts);

    for s in 0..=z_stations {
        let t = s as f32 / z_stations as f32;
        let z = -2.38 + t * 4.82;
        let (hw, belt_y, deck_y, floor_y, flare) = hypercar_station(t);

        // Wheel-well carve-in near front (+1.38) and rear (-1.36) axle centers
        let in_front_well = (-(z - 1.38).powi(2) / 0.16).exp();
        let in_rear_well = (-(z + 1.36).powi(2) / 0.18).exp();
        let well_cut = (in_front_well + in_rear_well).clamp(0.0, 1.0);

        for r in 0..ring_pts {
            let u = r as f32 / ring_pts as f32;
            let theta = u * std::f32::consts::TAU; // 0 = top center, PI/2 = +X right, PI = bottom, 3PI/2 = -X left
            let sin_t = theta.sin();
            let cos_t = theta.cos();

            // Superellipse-inspired sculpted automotive cross-section
            let side_x = sin_t.signum() * sin_t.abs().powf(0.72) * hw;
            let mid_y = (floor_y + deck_y) * 0.5;
            let half_h = (deck_y - floor_y) * 0.5;

            let mut y = if cos_t >= 0.0 {
                // Upper sculpted shoulder & hood crown with subtle central aero valley
                let hood_crown = cos_t.powf(0.68);
                let fender_ridge = (sin_t.abs() * (1.0 - cos_t.abs())).powf(1.2) * flare * 0.65;
                mid_y + half_h * hood_crown + fender_ridge
            } else {
                // Lower side-skirt tumblehome curving gently inward to flat underbody
                mid_y - half_h * (-cos_t).powf(0.65)
            };

            let mut x = side_x;
            // Tumblehome: narrow top shoulder slightly for aggressive planted stance
            if cos_t > 0.2 {
                x *= 1.0 - (cos_t - 0.2) * 0.14;
            }
            // Subtle side intake scallop on lower door flank
            if y < belt_y && y > floor_y + 0.08 {
                let intake = (-(z - 0.10).powi(2) / 0.55).exp();
                x *= 1.0 - intake * 0.09;
            }
            // Gently tuck lower sill inside wheel wells so tires sit cleanly inside flared arches
            if well_cut > 0.25 && y < floor_y + 0.36 && sin_t.abs() > 0.55 {
                x *= 1.0 - well_cut * 0.12;
                y = y.max(floor_y + 0.04);
            }

            let ao = if y <= floor_y + 0.08 {
                0.42
            } else {
                (0.62 + 0.38 * ((y - floor_y) / (deck_y - floor_y + 0.01)).clamp(0.0, 1.0))
                    * (1.0 - well_cut * 0.18)
            };

            positions.push(Vec3::new(x, y, z));
            uvs.push([u, t]);
            aos.push(ao);
        }
    }

    let mut indices: Vec<u32> = Vec::with_capacity(z_stations * ring_pts * 6 + ring_pts * 6);
    for s in 0..z_stations {
        let r0 = (s * ring_pts) as u32;
        let r1 = ((s + 1) * ring_pts) as u32;
        for r in 0..ring_pts {
            let rn = (r + 1) % ring_pts;
            let a = r0 + r as u32;
            let b = r0 + rn as u32;
            let c = r1 + r as u32;
            let d = r1 + rn as u32;
            // Outward CCW winding around +Z loft
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // Close rear transom cap (s = 0) and front nose cap (s = z_stations)
    let rear_center = positions.len() as u32;
    positions.push(Vec3::new(0.0, 0.54, -2.38));
    uvs.push([0.5, 0.0]);
    aos.push(0.55);
    for r in 0..ring_pts {
        let rn = (r + 1) % ring_pts;
        indices.extend_from_slice(&[rear_center, r as u32, rn as u32]);
    }

    let nose_center = positions.len() as u32;
    let last_ring = (z_stations * ring_pts) as u32;
    positions.push(Vec3::new(0.0, 0.30, 2.44));
    uvs.push([0.5, 1.0]);
    aos.push(0.75);
    for r in 0..ring_pts {
        let rn = (r + 1) % ring_pts;
        indices.extend_from_slice(&[nose_center, last_ring + rn as u32, last_ring + r as u32]);
    }

    build_smooth_mesh(positions, uvs, aos, indices)
}

/// Smooth teardrop fighter-jet cockpit canopy bubble blending seamlessly into fastback roofline.
fn build_sculpted_canopy() -> MeshData {
    let z_steps = 16usize;
    let arc_steps = 12usize;
    let mut positions = Vec::with_capacity((z_steps + 1) * (arc_steps + 1));
    let mut uvs = Vec::with_capacity((z_steps + 1) * (arc_steps + 1));
    let mut aos = Vec::with_capacity((z_steps + 1) * (arc_steps + 1));

    for s in 0..=z_steps {
        let t = s as f32 / z_steps as f32; // 0 = rear louver end (-1.45), 1 = front windshield base (+1.18)
        let z = -1.45 + t * 2.63;
        // Teardrop dome profile peaking smoothly over driver helmet at t ~ 0.45
        let env = (t * std::f32::consts::PI).sin().powf(0.72);
        let half_w = 0.78 * (0.28 + 0.72 * env);
        let base_y = 0.74 + (1.0 - t) * 0.08;
        let roof_h = 0.44 * env;

        for a in 0..=arc_steps {
            let u = a as f32 / arc_steps as f32; // 0 = -X left, 1 = +X right
            let angle = (u - 0.5) * std::f32::consts::PI; // -PI/2 .. +PI/2
            let x = angle.sin() * half_w;
            let y = base_y + angle.cos().powf(0.82) * roof_h;
            positions.push(Vec3::new(x, y, z));
            uvs.push([u, t]);
            aos.push(0.72 + 0.28 * angle.cos());
        }
    }

    let stride = (arc_steps + 1) as u32;
    let mut indices = Vec::with_capacity(z_steps * arc_steps * 6);
    for s in 0..z_steps as u32 {
        for a in 0..arc_steps as u32 {
            let i0 = s * stride + a;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    build_smooth_mesh(positions, uvs, aos, indices)
}

/// Detailed 5-spoke concave forged alloy wheel rim + ventilated brake rotor core.
fn build_forged_alloy_rim() -> MeshData {
    let mut rim = MeshData::default();
    // Outer metallic barrel lip
    rim.push_transformed(&build_cylinder(0.285, 0.355, 24, true), Mat4::IDENTITY);
    // Recessed central hub & lug boss
    rim.push_transformed(&build_cylinder(0.085, 0.38, 12, true), Mat4::IDENTITY);
    // 5 sculpted Y-spokes protruding cleanly to outer barrel on both faces
    let spoke = build_monolith_box(0.185, 0.026, 0.13);
    for i in 0..5 {
        let ang = (i as f32) * (std::f32::consts::TAU / 5.0);
        let rot = Quat::from_rotation_x(ang);
        let offset = rot * Vec3::new(0.0, 0.0, 0.13);
        rim.push_transformed(&spoke, Mat4::from_rotation_translation(rot, offset));
    }
    rim
}

fn build_smooth_mesh(
    positions: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    aos: Vec<f32>,
    indices: Vec<u32>,
) -> MeshData {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let face_n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        normals[a] += face_n;
        normals[b] += face_n;
        normals[c] += face_n;
    }

    let mut vertices = Vec::with_capacity(positions.len());
    for i in 0..positions.len() {
        let n = normals[i].normalize_or_zero();
        vertices.push(PbrVertex::new(
            positions[i].to_array(),
            if n.length_squared() > 0.0001 {
                n.to_array()
            } else {
                [0.0, 1.0, 0.0]
            },
            uvs[i],
            aos[i],
        ));
    }

    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}

/// Builds the complete multi-material VX-09 Obsidian Viper Mk.II hyper-coupe.
pub fn build_cyber_car_meshes() -> CyberCarMeshes {
    let chassis = build_sculpted_hypercar_body();
    let canopy = build_sculpted_canopy();

    // Forged Carbon-Fiber Aero Package (front splitter, side blades, rear diffuser strakes, sculpted GT wing)
    let mut carbon_aero = MeshData::default();
    // Front aerodynamic splitter & corner dive canards
    carbon_aero.push_transformed(
        &build_tapered_prism(1.04, 0.96, 0.045, 0.34, 0.24, -0.05),
        Mat4::from_translation(Vec3::new(0.0, 0.16, 2.26)),
    );
    // Side rocker ground-effect aero skirts
    let skirt = build_monolith_box(0.08, 0.035, 1.12);
    carbon_aero.push_transformed(&skirt, Mat4::from_translation(Vec3::new(-1.02, 0.18, 0.0)));
    carbon_aero.push_transformed(&skirt, Mat4::from_translation(Vec3::new(1.02, 0.18, 0.0)));
    // 5 vertical rear Venturi diffuser strakes under rear bumper
    let fin = build_monolith_box(0.02, 0.13, 0.26);
    for &fx in &[-0.64_f32, -0.32, 0.0, 0.32, 0.64] {
        carbon_aero.push_transformed(&fin, Mat4::from_translation(Vec3::new(fx, 0.25, -2.28)));
    }
    // Swan-neck rear wing struts stay fixed to rear deck; wing blade articulates via SceneGraph!
    let strut = build_tapered_prism(0.04, 0.03, 0.30, 0.20, 0.14, -0.06);
    carbon_aero.push_transformed(&strut, Mat4::from_translation(Vec3::new(-0.46, 0.88, -2.02)));
    carbon_aero.push_transformed(&strut, Mat4::from_translation(Vec3::new(0.46, 0.88, -2.02)));
    // Roof dorsal aero shark-fin intake
    carbon_aero.push_transformed(
        &build_tapered_prism(0.045, 0.015, 0.14, 0.42, 0.22, -0.12),
        Mat4::from_translation(Vec3::new(0.0, 1.05, -0.96)),
    );

    // Articulated Active GT Rear Wing Blade + Endplates (local pivot at (0,0,0), mounted at (0, 1.18, -2.08))
    // Hot-swapped live when `vx09_hypercar.glb` streams from CDN!
    let mut active_wing = MeshData::default();
    let wing_center = build_monolith_box(0.68, 0.036, 0.22);
    let wing_tip = build_monolith_box(0.26, 0.032, 0.20);
    active_wing.push_transformed(
        &wing_center,
        Mat4::from_rotation_translation(Quat::from_rotation_x(-0.08), Vec3::new(0.0, 0.02, -0.04)),
    );
    active_wing.push_transformed(
        &wing_tip,
        Mat4::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::YXZ, 0.08, -0.08, -0.10),
            Vec3::new(-0.88, -0.01, -0.02),
        ),
    );
    active_wing.push_transformed(
        &wing_tip,
        Mat4::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::YXZ, -0.08, -0.08, 0.10),
            Vec3::new(0.88, -0.01, -0.02),
        ),
    );
    let endplate = build_tapered_prism(0.025, 0.02, 0.20, 0.30, 0.24, -0.04);
    active_wing.push_transformed(&endplate, Mat4::from_translation(Vec3::new(-1.14, -0.08, -0.04)));
    active_wing.push_transformed(&endplate, Mat4::from_translation(Vec3::new(1.14, -0.08, -0.04)));

    // Ventilated Carbon-Ceramic Brake Disc Rotor (heats to glowing orange-red under heavy braking!)
    let mut brake_disc = MeshData::default();
    brake_disc.push_transformed(&build_cylinder(0.215, 0.068, 20, true), Mat4::IDENTITY);
    brake_disc.push_transformed(&build_cylinder(0.105, 0.095, 14, true), Mat4::IDENTITY);

    // Sleek Cyan Laser DRL Headlight Blades + Subtle Underbody Intake Slits
    let mut neon_trim = MeshData::default();
    let drl = build_monolith_box(0.26, 0.032, 0.10);
    neon_trim.push_transformed(
        &drl,
        Mat4::from_rotation_translation(Quat::from_rotation_y(0.24), Vec3::new(-0.62, 0.46, 2.26)),
    );
    neon_trim.push_transformed(
        &drl,
        Mat4::from_rotation_translation(Quat::from_rotation_y(-0.24), Vec3::new(0.62, 0.46, 2.26)),
    );
    // Subtle rear wing brake strip LED
    neon_trim.push_transformed(
        &build_monolith_box(0.22, 0.018, 0.025),
        Mat4::from_translation(Vec3::new(0.0, 1.12, -1.32)),
    );

    // Razor-Thin Full-Width Cyberpunk Crimson LED Tail Lightbar (feeds HDR Bloom!)
    let mut tail_bar = MeshData::default();
    tail_bar.push_transformed(
        &build_monolith_box(0.86, 0.042, 0.055),
        Mat4::from_translation(Vec3::new(0.0, 0.72, -2.38)),
    );
    // Wrap-around vertical tail light fangs
    let fang = build_monolith_box(0.04, 0.14, 0.08);
    tail_bar.push_transformed(&fang, Mat4::from_translation(Vec3::new(-0.88, 0.65, -2.35)));
    tail_bar.push_transformed(&fang, Mat4::from_translation(Vec3::new(0.88, 0.65, -2.35)));

    // Twin Tapered Plasma Nitro Afterburner Cones
    let mut nitro_flames = MeshData::default();
    let cone = build_tapered_prism(0.095, 0.02, 0.095, 0.66, 0.08, -0.44);
    nitro_flames.push_transformed(&cone, Mat4::from_translation(Vec3::new(-0.34, 0.34, -2.84)));
    nitro_flames.push_transformed(&cone, Mat4::from_translation(Vec3::new(0.34, 0.34, -2.84)));

    // Wide Low-Profile Slick Drift Tire + Detailed 5-Spoke Forged Alloy Rim
    let tire = build_cylinder(0.39, 0.34, 24, true);
    let rim = build_forged_alloy_rim();

    // Single-draw-call holographic Ghost Rival silhouette
    let mut ghost_hull = chassis.clone();
    ghost_hull.push_transformed(&canopy, Mat4::IDENTITY);

    CyberCarMeshes {
        chassis,
        canopy,
        carbon_aero,
        active_wing,
        brake_disc,
        neon_trim,
        tail_bar,
        nitro_flames,
        tire,
        rim,
        ghost_hull,
    }
}
