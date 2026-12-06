//! Single-Source Procedural Road Geometry & Ring-0 Rapier3D Surface Collider Builder (`road_geometry.rs`).
//!
//! Transforms a `ChunkRoadLayout` (from `road_graph.rs`) into:
//!   1. **GPU-Instanced Visual Placement Descriptors (`ChunkRoadVisuals`):**
//!      - 4-lane Arterial Boulevard arms & 2-lane City Street arms (with exact UV scaling for lane dashes)
//!      - Intersection asphalt hubs
//!      - Raised `+0.16m` beveled concrete footpaths & black-white striped Dhaka curbs (including
//!        seamless closing footpaths across the closed sides of 2-way & 3-way T-junctions!)
//!      - Crisp white zebra crosswalk stripes & stop lines at every signalized arm
//!   2. **Multi-Material Ring-0 Rapier3D Physics Trimesh (`ChunkRoadPhysicsMesh`):**
//!      - Per-triangle `RoadSurfaceKind` (`Asphalt`, `FootpathCurb`, `ParkGrass`)
//!      - Driveable beveled `0.22m` curb ramps rising smoothly from `y = 0.035m` asphalt to `y = 0.16m` footpath

use glam::{Mat4, Quat, Vec3};

use crate::chunk::DhakaDistrict;
use crate::components::{ChunkCoord, CHUNK_SIZE_M};
use crate::road_graph::{CardinalDir, ChunkRoadLayout, RoadClass, CROSSWALK_DEPTH_M};

/// Elevation of paved Dhaka asphalt surface above base terrain plane (meters).
pub const ROAD_ASPHALT_Y: f32 = 0.035;
/// Elevation of raised Dhaka concrete footpath top deck (meters).
pub const FOOTPATH_TOP_Y: f32 = 0.160;
/// Width of the 45-degree drive-up curb bevel ramp along road edges (meters).
pub const CURB_BEVEL_W: f32 = 0.22;
/// Elevation of crisp painted zebra crosswalk & stop-line decals above asphalt (meters).
pub const MARKING_DECAL_Y: f32 = 0.044;

/// Physical tire surface category per collision triangle (mapped to `spielcade_physics::SurfaceMaterial`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RoadSurfaceKind {
    /// Paved Dhaka asphalt road & intersection hub (`WetAsphalt`).
    Asphalt,
    /// Raised concrete footpath, curb bevel, or paved urban lot (`ApexCurb`).
    FootpathCurb,
    /// Open green Dhaka roadside playground field (`GravelShoulder`).
    ParkGrass,
}

/// GPU-instanced placement transform for one modular road/curb/crosswalk element.
#[derive(Copy, Clone, Debug)]
pub struct RoadVisualInstance {
    pub model: Mat4,
    pub tint_emissive: [f32; 4],
}

/// Complete set of modular GPU-instanced visual placements for one `128m × 128m` chunk.
#[derive(Clone, Debug, Default)]
pub struct ChunkRoadVisuals {
    pub arterial_arms: Vec<RoadVisualInstance>,
    pub street_arms: Vec<RoadVisualInstance>,
    pub hubs: Vec<RoadVisualInstance>,
    pub footpaths: Vec<RoadVisualInstance>,
    pub markings: Vec<RoadVisualInstance>,
}

/// Single-chunk multi-material static trimesh ready for `PhysicsWorld::add_chunk_static_trimesh`.
#[derive(Clone, Debug, Default)]
pub struct ChunkRoadPhysicsMesh {
    pub vertices: Vec<Vec3>,
    pub indices: Vec<[u32; 3]>,
    pub surfaces: Vec<RoadSurfaceKind>,
}

impl ChunkRoadPhysicsMesh {
    /// Appends an upward-facing quad (`p00 -> p10 -> p11 -> p01` in CCW order when viewed from `+Y`).
    /// Automatically verifies winding so the triangle normal always points upward (`+Y`).
    fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, surface: RoadSurfaceKind) {
        let base = self.vertices.len() as u32;
        let n = (b - a).cross(c - a);
        self.vertices.extend_from_slice(&[a, b, c, d]);
        if n.y >= 0.0 {
            self.indices.push([base, base + 1, base + 2]);
            self.indices.push([base, base + 2, base + 3]);
        } else {
            self.indices.push([base, base + 2, base + 1]);
            self.indices.push([base, base + 3, base + 2]);
        }
        self.surfaces.push(surface);
        self.surfaces.push(surface);
    }

    /// Appends a horizontal axis-aligned rectangular strip spanning `[x0, x1] × [z0, z1]` at `y`.
    fn push_flat_rect(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, surface: RoadSurfaceKind) {
        let lo_x = x0.min(x1);
        let hi_x = x0.max(x1);
        let lo_z = z0.min(z1);
        let hi_z = z0.max(z1);
        if (hi_x - lo_x) < 0.05 || (hi_z - lo_z) < 0.05 {
            return;
        }
        self.push_quad(
            Vec3::new(lo_x, y, lo_z),
            Vec3::new(lo_x, y, hi_z),
            Vec3::new(hi_x, y, hi_z),
            Vec3::new(hi_x, y, lo_z),
            surface,
        );
    }

    /// Appends a raised footpath strip (`y = FOOTPATH_TOP_Y`) with a smooth beveled drive-up curb ramp
    /// along its road-facing edge (`road_side_sign`: `-1.0` means road is on local `-X`, `+1.0` on `+X`).
    fn push_footpath_with_bevel(
        &mut self,
        origin: Vec3,
        rot: Quat,
        width: f32,
        length: f32,
        road_on_neg_x: bool,
    ) {
        if width < 0.3 || length < 0.2 {
            return;
        }
        let bevel = CURB_BEVEL_W.min(width * 0.35);
        let xform = |x: f32, y: f32, z: f32| origin + rot * Vec3::new(x, y, z);

        if road_on_neg_x {
            // Road edge is at local x = 0 (y = ROAD_ASPHALT_Y), ramps up to x = bevel (y = FOOTPATH_TOP_Y)
            self.push_quad(
                xform(0.0, ROAD_ASPHALT_Y, 0.0),
                xform(0.0, ROAD_ASPHALT_Y, length),
                xform(bevel, FOOTPATH_TOP_Y, length),
                xform(bevel, FOOTPATH_TOP_Y, 0.0),
                RoadSurfaceKind::FootpathCurb,
            );
            self.push_quad(
                xform(bevel, FOOTPATH_TOP_Y, 0.0),
                xform(bevel, FOOTPATH_TOP_Y, length),
                xform(width, FOOTPATH_TOP_Y, length),
                xform(width, FOOTPATH_TOP_Y, 0.0),
                RoadSurfaceKind::FootpathCurb,
            );
        } else {
            // Road edge is at local x = width (y = ROAD_ASPHALT_Y), ramps up to x = width - bevel
            self.push_quad(
                xform(0.0, FOOTPATH_TOP_Y, 0.0),
                xform(0.0, FOOTPATH_TOP_Y, length),
                xform(width - bevel, FOOTPATH_TOP_Y, length),
                xform(width - bevel, FOOTPATH_TOP_Y, 0.0),
                RoadSurfaceKind::FootpathCurb,
            );
            self.push_quad(
                xform(width - bevel, FOOTPATH_TOP_Y, 0.0),
                xform(width - bevel, FOOTPATH_TOP_Y, length),
                xform(width, ROAD_ASPHALT_Y, length),
                xform(width, ROAD_ASPHALT_Y, 0.0),
                RoadSurfaceKind::FootpathCurb,
            );
        }
    }
}

/// Builds GPU-instanced visual transforms for roads, hubs, raised Dhaka footpaths, zebra crosswalks,
/// and stop lines using urban defaults (for full biome-aware roads/verges use `build_chunk_road_visuals_for_biome`).
pub fn build_chunk_road_visuals(layout: &ChunkRoadLayout) -> ChunkRoadVisuals {
    build_chunk_road_visuals_for_biome(layout, DhakaDistrict::CommercialHub)
}

/// Builds biome-aware GPU-instanced visual transforms for roads, hubs, curbs/natural verges & crosswalks:
///   - Urban (`CommercialHub`, `OldTownBazaar`, `ResidentialLane`): Dhaka black/white curbs + full zebra markings.
///   - Countryside/Nature (`RuralVillage`, `RoadsideParkField`, `MountainHills`, `TropicalJungle`): weathered
///     country tarmac (`a = 1.0`) + lush earthy/grassy road verges (`a = 1.0`, NO repetitive black/white curbs!).
///   - Coastal (`CoastalSea`): bright Marine Drive coastal road (`a = 1.0`) + sunlit sandstone promenade (`a = 2.0`).
pub fn build_chunk_road_visuals_for_biome(
    layout: &ChunkRoadLayout,
    district: DhakaDistrict,
) -> ChunkRoadVisuals {
    let mut out = ChunkRoadVisuals::default();
    let center = layout.coord.world_center();
    let half_chunk = CHUNK_SIZE_M * 0.5;
    let hub_s = layout.hub_half_extent;

    let (road_tint, footpath_tint) = match district {
        DhakaDistrict::CoastalSea => (
            [0.95, 0.96, 0.98, 1.0], // Sun-bleached Marine Drive coastal asphalt
            [1.00, 0.95, 0.84, 2.0], // Mode 13.0 (a=2.0): Sunlit coastal sandstone promenade!
        ),
        DhakaDistrict::RuralVillage => (
            [0.90, 0.86, 0.78, 1.0], // Weathered warm countryside tarmac
            [0.96, 1.02, 0.84, 1.0], // Mode 13.0 (a=1.0): Natural rural earthy grass verge!
        ),
        DhakaDistrict::RoadsideParkField => (
            [0.94, 0.94, 0.92, 1.0], // Parkland scenic asphalt
            [0.92, 1.08, 0.78, 1.0], // Mode 13.0 (a=1.0): Vibrant meadow grass road verge!
        ),
        DhakaDistrict::MountainHills => (
            [0.88, 0.90, 0.92, 1.0], // Cool highland granite-chip road
            [0.82, 0.98, 0.74, 1.0], // Mode 13.0 (a=1.0): Highland moss-and-grass verge!
        ),
        DhakaDistrict::TropicalJungle => (
            [0.84, 0.86, 0.82, 1.0], // Shaded canopy forest tarmac
            [0.72, 0.96, 0.68, 1.0], // Mode 13.0 (a=1.0): Deep jungle undergrowth shoulder!
        ),
        _ => (
            [1.0, 1.0, 1.0, 0.0],    // Authentic Dhaka city bitumen
            [0.92, 0.90, 0.87, 0.0], // Mode 13.0 (a=0.0): Iconic black/white urban curb + concrete tiles!
        ),
    };

    // 1. Intersection Hub asphalt square
    out.hubs.push(RoadVisualInstance {
        model: Mat4::from_scale_rotation_translation(
            Vec3::new(hub_s, 1.0, hub_s),
            Quat::IDENTITY,
            center,
        ),
        tint_emissive: road_tint,
    });

    // 2. Connected Road Arms + Left/Right Biome-Aware Road Verges + Zebra Crosswalks & Stop Lines
    for arm in &layout.arms {
        let arm_len = (half_chunk - hub_s).max(1.0);
        let dir_v = arm.dir.unit_vec();
        let rot = Quat::from_rotation_y(arm.dir.yaw_rad());
        let right_v = rot * Vec3::X;
        let arm_start = center + dir_v * hub_s;

        let arm_inst = RoadVisualInstance {
            model: Mat4::from_scale_rotation_translation(
                Vec3::new(arm.asphalt_half_width, 1.0, arm_len),
                rot,
                arm_start,
            ),
            tint_emissive: road_tint,
        };
        match arm.road_class {
            RoadClass::ArterialBoulevard => out.arterial_arms.push(arm_inst),
            RoadClass::CityStreet => out.street_arms.push(arm_inst),
        }

        // Flanking road shoulders/footpaths (unit footpath mesh: x in [0..1], z in [0..1])
        let sw = arm.sidewalk_width;
        let fp_pos_right = arm_start + right_v * arm.asphalt_half_width;
        out.footpaths.push(RoadVisualInstance {
            model: Mat4::from_scale_rotation_translation(
                Vec3::new(sw, 1.0, arm_len),
                rot,
                fp_pos_right,
            ),
            tint_emissive: footpath_tint,
        });
        let fp_pos_left = arm_start + dir_v * arm_len - right_v * arm.asphalt_half_width;
        let rot_flip = Quat::from_rotation_y(arm.dir.opposite().yaw_rad());
        out.footpaths.push(RoadVisualInstance {
            model: Mat4::from_scale_rotation_translation(
                Vec3::new(sw, 1.0, arm_len),
                rot_flip,
                fp_pos_left,
            ),
            tint_emissive: footpath_tint,
        });

        // Signalized 3-way T-junctions & 4-way crossroads get crisp white Zebra Crosswalks & Stop Lines!
        if layout.has_traffic_signal {
            let stripe_count = if arm.road_class == RoadClass::ArterialBoulevard {
                8
            } else {
                5
            };
            let usable_w = (arm.asphalt_half_width - 0.55) * 2.0;
            let pitch = usable_w / (stripe_count as f32);
            let bar_half_w = (pitch * 0.28).max(0.28);
            let bar_half_l = CROSSWALK_DEPTH_M * 0.46;

            for i in 0..stripe_count {
                let lat = -usable_w * 0.5 + ((i as f32) + 0.5) * pitch;
                let p = arm.crosswalk.center + right_v * lat + Vec3::Y * MARKING_DECAL_Y;
                out.markings.push(RoadVisualInstance {
                    model: Mat4::from_scale_rotation_translation(
                        Vec3::new(bar_half_w, 1.0, bar_half_l),
                        rot,
                        p,
                    ),
                    tint_emissive: [0.84, 0.85, 0.87, 0.0],
                });
            }

            // Solid white Stop Line across the incoming half of the road just before the crosswalk
            let stop_half_w = (arm.asphalt_half_width * 0.46).max(1.8);
            let stop_p = arm.stop_line_pos + Vec3::Y * MARKING_DECAL_Y;
            out.markings.push(RoadVisualInstance {
                model: Mat4::from_scale_rotation_translation(
                    Vec3::new(stop_half_w, 1.0, 0.28),
                    rot,
                    stop_p,
                ),
                tint_emissive: [0.86, 0.87, 0.89, 0.0],
            });
        }
    }

    // 3. Closing Footpath / Natural Verge on UNCONNECTED sides of 2-way & 3-way T-junctions!
    let close_sw = 3.2_f32;
    let close_len = hub_s * 2.0;
    for dir in CardinalDir::ALL {
        if layout.has_arm(dir) {
            continue;
        }
        let dir_v = dir.unit_vec();
        let rot_away = Quat::from_rotation_y(match dir {
            CardinalDir::East => 0.0,
            CardinalDir::South => std::f32::consts::FRAC_PI_2,
            CardinalDir::West => std::f32::consts::PI,
            CardinalDir::North => -std::f32::consts::FRAC_PI_2,
        });
        let z_axis = rot_away * Vec3::Z;
        let origin = center + dir_v * hub_s - z_axis * hub_s;
        out.footpaths.push(RoadVisualInstance {
            model: Mat4::from_scale_rotation_translation(
                Vec3::new(close_sw, 1.0, close_len),
                rot_away,
                origin,
            ),
            tint_emissive: footpath_tint,
        });
    }

    out
}

/// Builds the exact multi-material Ring-0 Rapier3D BVH trimesh for one `128m × 128m` chunk,
/// matching every visual asphalt road arm, intersection hub, raised `+0.16m` footpath, beveled curb,
/// and base ground lot (`ParkGrass` in parks, `FootpathCurb` in paved urban yards).
pub fn build_chunk_road_physics(
    coord: ChunkCoord,
    world_seed: u64,
    district: DhakaDistrict,
) -> ChunkRoadPhysicsMesh {
    let layout = ChunkRoadLayout::generate(coord, world_seed);
    let mut mesh = ChunkRoadPhysicsMesh::default();
    let orig = coord.world_origin();
    let center = coord.world_center();
    let half_chunk = CHUNK_SIZE_M * 0.5;
    let hub_s = layout.hub_half_extent;

    // 1. Base Ground Plane at y = 0.0 (Natural turf/sand/soil in Countryside/Coastal/Park biomes, paved yard in Town)
    let ground_surface = if district.is_urban() {
        RoadSurfaceKind::FootpathCurb
    } else {
        RoadSurfaceKind::ParkGrass
    };
    mesh.push_flat_rect(
        orig.x,
        orig.x + CHUNK_SIZE_M,
        orig.z,
        orig.z + CHUNK_SIZE_M,
        0.0,
        ground_surface,
    );

    // 2. Intersection Hub Asphalt at y = ROAD_ASPHALT_Y
    mesh.push_flat_rect(
        center.x - hub_s,
        center.x + hub_s,
        center.z - hub_s,
        center.z + hub_s,
        ROAD_ASPHALT_Y,
        RoadSurfaceKind::Asphalt,
    );

    // 3. Connected Road Arms (Asphalt) + Raised Beveled Footpaths (`+0.16m`)
    for arm in &layout.arms {
        let arm_len = (half_chunk - hub_s).max(1.0);
        let dir_v = arm.dir.unit_vec();
        let rot = Quat::from_rotation_y(arm.dir.yaw_rad());
        let right_v = rot * Vec3::X;
        let arm_start = center + dir_v * hub_s;
        let hw = arm.asphalt_half_width;

        // Road arm asphalt quad
        let p0 = arm_start - right_v * hw + Vec3::Y * ROAD_ASPHALT_Y;
        let p1 = arm_start + right_v * hw + Vec3::Y * ROAD_ASPHALT_Y;
        let p2 = arm_start + dir_v * arm_len + right_v * hw + Vec3::Y * ROAD_ASPHALT_Y;
        let p3 = arm_start + dir_v * arm_len - right_v * hw + Vec3::Y * ROAD_ASPHALT_Y;
        mesh.push_quad(p0, p3, p2, p1, RoadSurfaceKind::Asphalt);

        // Right & Left beveled raised footpaths along this arm
        let sw = arm.sidewalk_width;
        mesh.push_footpath_with_bevel(arm_start + right_v * hw, rot, sw, arm_len, true);
        mesh.push_footpath_with_bevel(arm_start - right_v * (hw + sw), rot, sw, arm_len, false);
    }

    // 4. Closing Raised Beveled Footpaths on closed sides of 2-way & 3-way T-junctions
    let close_sw = 3.2_f32;
    let close_len = hub_s * 2.0;
    for dir in CardinalDir::ALL {
        if layout.has_arm(dir) {
            continue;
        }
        let dir_v = dir.unit_vec();
        let rot_away = Quat::from_rotation_y(match dir {
            CardinalDir::East => 0.0,
            CardinalDir::South => std::f32::consts::FRAC_PI_2,
            CardinalDir::West => std::f32::consts::PI,
            CardinalDir::North => -std::f32::consts::FRAC_PI_2,
        });
        let z_axis = rot_away * Vec3::Z;
        let origin = center + dir_v * hub_s - z_axis * hub_s;
        mesh.push_footpath_with_bevel(origin, rot_away, close_sw, close_len, true);
    }

    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_visuals_and_physics_generate_clean_upward_geometry_across_all_junction_types() {
        let seed = 2026_u64;
        // (0,0) = 4-way crossroad, (1,0) = 3-way T-junction park field, (1,-1) = 2-way straight!
        let cases = [
            (ChunkCoord::new(0, 0), DhakaDistrict::CommercialHub, true),
            (ChunkCoord::new(1, 0), DhakaDistrict::RoadsideParkField, true),
            (ChunkCoord::new(1, -1), DhakaDistrict::ResidentialLane, false),
        ];

        for (coord, district, expect_markings) in cases {
            let layout = ChunkRoadLayout::generate(coord, seed);
            let vis = build_chunk_road_visuals(&layout);
            assert_eq!(vis.hubs.len(), 1);
            assert_eq!(vis.arterial_arms.len() + vis.street_arms.len(), layout.arms.len());
            // Each connected arm has 2 flanking footpaths + each closed side has 1 closing footpath
            let expected_footpaths = layout.arms.len() * 2 + (4 - layout.arms.len());
            assert_eq!(vis.footpaths.len(), expected_footpaths);
            if expect_markings {
                assert!(!vis.markings.is_empty(), "Signalized junction {:?} must generate crosswalks", coord);
            } else {
                assert!(vis.markings.is_empty(), "Unsignalized 2-way road {:?} must skip crosswalks", coord);
            }

            let phys = build_chunk_road_physics(coord, seed, district);
            assert_eq!(phys.indices.len(), phys.surfaces.len());
            assert!(phys.indices.len() >= 16);

            // Verify every single collision triangle is finite and has an upward-pointing normal (y > 0)
            let mut has_asphalt = false;
            let mut has_curb = false;
            let mut has_grass = false;
            for (tri, &surf) in phys.indices.iter().zip(phys.surfaces.iter()) {
                let a = phys.vertices[tri[0] as usize];
                let b = phys.vertices[tri[1] as usize];
                let c = phys.vertices[tri[2] as usize];
                assert!(a.is_finite() && b.is_finite() && c.is_finite());
                let n = (b - a).cross(c - a);
                assert!(n.y > 0.0, "Inverted or degenerate physics triangle in {:?}: n={:?}", coord, n);
                match surf {
                    RoadSurfaceKind::Asphalt => has_asphalt = true,
                    RoadSurfaceKind::FootpathCurb => has_curb = true,
                    RoadSurfaceKind::ParkGrass => has_grass = true,
                }
            }
            assert!(has_asphalt && has_curb);
            if district == DhakaDistrict::RoadsideParkField {
                assert!(has_grass, "RoadsideParkField must expose ParkGrass triangles!");
            }
        }
    }
}
