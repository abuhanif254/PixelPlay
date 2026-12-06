//! Single-Source Procedural Dhaka Road Network Graph (`road_graph.rs`).
//!
//! Generates an infinite, deterministic, border-continuous road network across `128m × 128m` chunks
//! featuring:
//!   - **2-Way Straight Roads** (arterial boulevards & residential lanes)
//!   - **2-Way Sweeping Corners** (smooth curved neighborhood turns)
//!   - **3-Way T-Junctions** (signalized Dhaka side-street merges)
//!   - **4-Way Crossroads** (full signalized Dhaka avenue intersections)
//!
//! ### Mathematical Guarantees
//! Using an even-stride Arterial Boulevard backbone combined with disjoint per-`(odd, odd)` block
//! side-street masks, every single chunk `(cx, cz)` across $\mathbb{Z}^2$ satisfies:
//!   1. **Exact Border Symmetry:** Arm `(A, dir)` exists iff `(A + dir, dir.opposite())` exists,
//!      with identical `RoadClass`, asphalt width, lane count, and `< 1mm` lane-spline stitching.
//!   2. **Zero Dead-Ends:** Every chunk has `degree >= 2` (2, 3, or 4 connected road arms).
//!   3. **100% Global Connectivity:** Every chunk is reachable from `(0, 0)` via legal road edges
//!      (enabling reliable Police A* pursuit routing and endless city cruising).

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use glam::Vec3;

use crate::components::{ChunkCoord, SignalPhase, CHUNK_SIZE_M};

/// Authentic Bangladesh/Dhaka left-hand traffic rule (`true` = vehicles drive on the left side).
pub const DRIVE_ON_LEFT: bool = true;

/// Zebra crosswalk width along the road axis (meters).
pub const CROSSWALK_DEPTH_M: f32 = 3.4;

/// Cardinal directions aligned with the world XZ grid (`North = +Z`, `East = +X`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CardinalDir {
    North = 0, // +Z
    East = 1,  // +X
    South = 2, // -Z
    West = 3,  // -X
}

impl CardinalDir {
    pub const ALL: [CardinalDir; 4] = [
        CardinalDir::North,
        CardinalDir::East,
        CardinalDir::South,
        CardinalDir::West,
    ];

    #[inline]
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    #[inline]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }

    #[inline]
    pub const fn delta(self) -> (i32, i32) {
        match self {
            Self::North => (0, 1),
            Self::East => (1, 0),
            Self::South => (0, -1),
            Self::West => (-1, 0),
        }
    }

    #[inline]
    pub fn neighbor(self, coord: ChunkCoord) -> ChunkCoord {
        let (dx, dz) = self.delta();
        ChunkCoord::new(coord.cx + dx, coord.cz + dz)
    }

    #[inline]
    pub const fn unit_vec(self) -> Vec3 {
        match self {
            Self::North => Vec3::Z,
            Self::East => Vec3::X,
            Self::South => Vec3::NEG_Z,
            Self::West => Vec3::NEG_X,
        }
    }

    #[inline]
    pub const fn signal_axis(self) -> SignalAxis {
        match self {
            Self::North | Self::South => SignalAxis::NorthSouth,
            Self::East | Self::West => SignalAxis::EastWest,
        }
    }

    /// Yaw rotation (radians around +Y) aligning a local `+Z` mesh with this cardinal direction.
    #[inline]
    pub fn yaw_rad(self) -> f32 {
        match self {
            Self::North => 0.0,
            Self::East => std::f32::consts::FRAC_PI_2,
            Self::South => std::f32::consts::PI,
            Self::West => -std::f32::consts::FRAC_PI_2,
        }
    }
}

/// Signal timing group controlling right-of-way at 3-way & 4-way Dhaka intersections.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SignalAxis {
    NorthSouth,
    EastWest,
}

impl SignalAxis {
    /// Returns `true` when vehicles on this axis have a Green signal.
    #[inline]
    pub const fn is_green(self, phase: SignalPhase) -> bool {
        matches!(
            (self, phase),
            (Self::NorthSouth, SignalPhase::NorthSouthGreen)
                | (Self::EastWest, SignalPhase::EastWestGreen)
        )
    }

    /// Returns `true` when vehicles on this axis face a Yellow caution phase.
    #[inline]
    pub const fn is_yellow(self, phase: SignalPhase) -> bool {
        matches!(
            (self, phase),
            (Self::NorthSouth, SignalPhase::NorthSouthYellow)
                | (Self::EastWest, SignalPhase::EastWestYellow)
        )
    }
}

/// Road hierarchy class determining asphalt width, footpath width, lanes, and speed limit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RoadClass {
    /// Major 4-lane Dhaka boulevard (`18m` asphalt + `3.5m` footpaths each side, `60 km/h`).
    ArterialBoulevard,
    /// Bustling 2-lane Dhaka neighborhood/bazaar street (`11m` asphalt + `3.0m` footpaths, `40 km/h`).
    CityStreet,
}

impl RoadClass {
    #[inline]
    pub const fn asphalt_half_width(self) -> f32 {
        match self {
            Self::ArterialBoulevard => 9.0,
            Self::CityStreet => 5.5,
        }
    }

    #[inline]
    pub const fn sidewalk_width(self) -> f32 {
        match self {
            Self::ArterialBoulevard => 3.5,
            Self::CityStreet => 3.0,
        }
    }

    #[inline]
    pub const fn total_corridor_half_width(self) -> f32 {
        self.asphalt_half_width() + self.sidewalk_width()
    }

    #[inline]
    pub const fn lanes_per_dir(self) -> u8 {
        match self {
            Self::ArterialBoulevard => 2,
            Self::CityStreet => 1,
        }
    }

    #[inline]
    pub const fn speed_limit_kmh(self) -> f32 {
        match self {
            Self::ArterialBoulevard => 60.0,
            Self::CityStreet => 40.0,
        }
    }

    /// Lateral distance (meters from road centerline) for `lane_index` (`0` = inner, `1` = outer).
    #[inline]
    pub const fn lane_center_offset(self, lane_index: u8) -> f32 {
        match (self, lane_index) {
            (Self::ArterialBoulevard, 0) => 2.35,
            (Self::ArterialBoulevard, _) => 6.55,
            (Self::CityStreet, _) => 2.75,
        }
    }
}

/// Classification of the road junction inside a `128m × 128m` chunk.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum IntersectionKind {
    Straight2Way,
    Corner2Way,
    TJunction3Way,
    Crossroad4Way,
}

impl IntersectionKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Straight2Way => "2-WAY STRAIGHT",
            Self::Corner2Way => "2-WAY CORNER",
            Self::TJunction3Way => "3-WAY T-JUNCTION",
            Self::Crossroad4Way => "4-WAY CROSSROAD",
        }
    }

    pub fn from_arm_mask(mask: u8) -> Self {
        match mask.count_ones() {
            4 => Self::Crossroad4Way,
            3 => Self::TJunction3Way,
            2 => {
                let ns = CardinalDir::North.bit() | CardinalDir::South.bit();
                let ew = CardinalDir::East.bit() | CardinalDir::West.bit();
                if mask == ns || mask == ew {
                    Self::Straight2Way
                } else {
                    Self::Corner2Way
                }
            }
            _ => Self::Straight2Way,
        }
    }
}

/// Pedestrian zebra crossing rectangle painted across a road arm just outside the junction core.
#[derive(Copy, Clone, Debug)]
pub struct CrosswalkZone {
    pub center: Vec3,
    pub half_width: f32,
    pub half_depth: f32,
    pub arm_dir: CardinalDir,
}

/// One connected road arm extending from the chunk's junction hub to its `128m` border midpoint.
#[derive(Copy, Clone, Debug)]
pub struct RoadArm {
    pub dir: CardinalDir,
    pub road_class: RoadClass,
    pub asphalt_half_width: f32,
    pub sidewalk_width: f32,
    pub lanes_per_dir: u8,
    pub speed_limit_kmh: f32,
    pub border_point: Vec3,
    pub stop_line_dist_from_center: f32,
    pub stop_line_pos: Vec3,
    pub crosswalk: CrosswalkZone,
    pub signal_axis: SignalAxis,
}

/// Continuous polyline lane trajectory through a chunk (border entry -> stop line -> turn arc -> border exit).
#[derive(Clone, Debug)]
pub struct LaneSpline {
    pub id: u16,
    pub entry_dir: CardinalDir,
    pub exit_dir: CardinalDir,
    pub entry_lane: u8,
    pub exit_lane: u8,
    pub speed_limit_kmh: f32,
    pub stop_line_waypoint_idx: Option<usize>,
    pub signal_axis: Option<SignalAxis>,
    pub waypoints: Vec<Vec3>,
}

impl LaneSpline {
    /// Total arc length (meters) of this lane trajectory across the chunk.
    pub fn total_length(&self) -> f32 {
        self.waypoints
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .sum()
    }

    /// Evaluates `(world_pos, forward_tangent)` at normalized progress `t in [0.0, 1.0]`.
    pub fn sample(&self, t: f32) -> (Vec3, Vec3) {
        if self.waypoints.len() < 2 {
            let p = self.waypoints.first().copied().unwrap_or(Vec3::ZERO);
            return (p, Vec3::Z);
        }
        let total = self.total_length().max(0.001);
        let target_dist = t.clamp(0.0, 1.0) * total;
        let mut accum = 0.0_f32;
        for seg in self.waypoints.windows(2) {
            let len = seg[0].distance(seg[1]);
            if accum + len >= target_dist || len <= 0.0001 {
                let frac = if len > 0.0001 {
                    ((target_dist - accum) / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pos = seg[0].lerp(seg[1], frac);
                let tan = (seg[1] - seg[0]).normalize_or_zero();
                return (pos, tan);
            }
            accum += len;
        }
        let n = self.waypoints.len();
        let tan = (self.waypoints[n - 1] - self.waypoints[n - 2]).normalize_or_zero();
        (self.waypoints[n - 1], tan)
    }
}

/// Complete single-source road topology, crosswalks, stop lines & lane splines for one `128m × 128m` chunk.
#[derive(Clone, Debug)]
pub struct ChunkRoadLayout {
    pub coord: ChunkCoord,
    pub kind: IntersectionKind,
    pub arm_mask: u8,
    pub hub_half_extent: f32,
    pub has_traffic_signal: bool,
    pub arms: Vec<RoadArm>,
    pub lanes: Vec<LaneSpline>,
}

/// Lateral lane-offset unit vector for a vehicle traveling along `travel_dir` (in XZ plane).
#[inline]
pub fn traffic_lateral_vec(travel_dir: Vec3) -> Vec3 {
    if DRIVE_ON_LEFT {
        Vec3::Y.cross(travel_dir).normalize_or_zero()
    } else {
        travel_dir.cross(Vec3::Y).normalize_or_zero()
    }
}

/// Stride-3 Organic Dhaka Superblock Interior Road Mask (12 undirected CityStreet edges).
///
/// Inside each `3 × 3` arterial superblock `(sx, sz) = (cx.div_euclid(3), cz.div_euclid(3))`,
/// the 4 interior neighborhood chunks `(SW=(1,1), SE=(2,1), NW=(1,2), NE=(2,2))` share 12 bits:
///   - `0: SW-W`, `1: SW-S`, `2: SE-S`, `3: SE-E`, `4: NW-W`, `5: NW-N`, `6: NE-N`, `7: NE-E`
///   - `8: SW-SE`, `9: NW-NE`, `10: SW-NW`, `11: SE-NE`
///
/// Every curated pattern guarantees `degree >= 2` for all 4 cells, 100% global connectivity,
/// and organic non-repetitive alternation of 4-lane boulevards, winding corners, and T-junctions!
fn superblock_interior_mask(sx: i32, sz: i32, world_seed: u64) -> u16 {
    const SW_W: u16 = 1 << 0;
    const SW_S: u16 = 1 << 1;
    const SE_S: u16 = 1 << 2;
    const SE_E: u16 = 1 << 3;
    const NW_W: u16 = 1 << 4;
    const NW_N: u16 = 1 << 5;
    const NE_N: u16 = 1 << 6;
    const NE_E: u16 = 1 << 7;
    const SW_SE: u16 = 1 << 8;
    const NW_NE: u16 = 1 << 9;
    const SW_NW: u16 = 1 << 10;
    const SE_NE: u16 = 1 << 11;

    const PATTERNS: [u16; 8] = [
        // 0: Winding S-Curve Neighborhood (SW corner -> SE T -> NE corner -> NW T)
        SW_S | SW_SE | SE_NE | SE_E | NW_NE | NW_W | NW_N,
        // 1: Reverse Winding S-Curve (SW corner -> NW corner -> NE T -> SE T)
        SW_W | SW_NW | NW_NE | NE_N | SE_NE | SE_S | SE_E,
        // 2: Central Courtyard Park Ring (4 T-junctions framing a lush central park block!)
        SW_SE | NW_NE | SW_NW | SE_NE | SW_W | SE_S | NE_E | NW_N,
        // 3: Twin East-West Bazaar Lanes + Cross Connector
        SW_W | SW_SE | SE_E | SE_NE | NW_W | NW_NE | NE_E | NE_N,
        // 4: Twin North-South Residential Lanes + Link
        SW_S | SW_NW | NW_N | SW_SE | SE_S | SE_NE | NE_N | NW_W,
        // 5: Sweeping North-South Spine + Corner Bend
        SW_S | SW_NW | NW_NE | NE_E | SE_NE | SE_S,
        // 6: Diagonal Z-Curve Loop (2 Corners + 2 Tees)
        SW_W | SW_SE | SE_NE | NE_N | NW_NE | SW_NW,
        // 7: Grand Bazaar Cross + Corner Bypass
        SW_W | SW_S | SW_SE | SW_NW | SE_E | SE_NE | NW_NE | NW_N,
    ];

    // Curate spawn-adjacent superblocks so (1, 0) is an exact 3-way T-junction facing Park Field
    // and (1, 1) immediately presents a sweeping 2-way Dhaka neighborhood corner!
    if sx == 0 && sz == 0 {
        return PATTERNS[0];
    }
    if sx == 0 && sz == -1 {
        return PATTERNS[1];
    }

    let h = ChunkCoord::new(sx, sz).deterministic_seed(world_seed ^ 0x524F_4144_u64);
    PATTERNS[(h as usize) % PATTERNS.len()]
}

/// Evaluates the shared undirected road edge between `coord` and `dir.neighbor(coord)`.
/// Guaranteed symmetric (`edge_road_class(A, d) == edge_road_class(A + d, d.opposite())`),
/// zero dead-ends (`degree >= 2`), and 100% global road connectivity across $\mathbb{Z}^2$.
pub fn edge_road_class(coord: ChunkCoord, dir: CardinalDir, world_seed: u64) -> Option<RoadClass> {
    let nb = dir.neighbor(coord);

    // 1. Stride-3 Arterial Boulevard Backbone (every 384m -> distinct grand boulevards!)
    match dir {
        CardinalDir::East | CardinalDir::West => {
            if coord.cz.rem_euclid(3) == 0 {
                return Some(RoadClass::ArterialBoulevard);
            }
        }
        CardinalDir::North | CardinalDir::South => {
            if coord.cx.rem_euclid(3) == 0 {
                return Some(RoadClass::ArterialBoulevard);
            }
        }
    }

    // 2. Normalize the undirected edge `(coord, nb)` to find its owning Stride-3 superblock `(sx, sz)`
    //    and exact 12-bit interior edge index!
    let (a, b) = if (coord.cx, coord.cz) <= (nb.cx, nb.cz) {
        (coord, nb)
    } else {
        (nb, coord)
    };
    // Because `a <= b` lexicographically, either:
    //   - Horizontal edge: `a = (x, z)`, `b = (x + 1, z)` with `z % 3 != 0`
    //   - Vertical edge:   `a = (x, z)`, `b = (x, z + 1)` with `x % 3 != 0`
    let (sx, sz, bit_idx) = if b.cx == a.cx + 1 {
        let rz = a.cz.rem_euclid(3); // 1 or 2
        let rx_a = a.cx.rem_euclid(3); // 0, 1, or 2
        let sz = a.cz.div_euclid(3);
        match (rx_a, rz) {
            (0, 1) => (a.cx.div_euclid(3), sz, 0u16), // Arterial(0,1) <-> SW(1,1) => SW_W
            (1, 1) => (a.cx.div_euclid(3), sz, 8u16), // SW(1,1) <-> SE(2,1)       => SW_SE
            (2, 1) => (a.cx.div_euclid(3), sz, 3u16), // SE(2,1) <-> Arterial(3,1) => SE_E
            (0, 2) => (a.cx.div_euclid(3), sz, 4u16), // Arterial(0,2) <-> NW(1,2) => NW_W
            (1, 2) => (a.cx.div_euclid(3), sz, 9u16), // NW(1,2) <-> NE(2,2)       => NW_NE
            (2, 2) => (a.cx.div_euclid(3), sz, 7u16), // NE(2,2) <-> Arterial(3,2) => NE_E
            _ => return None,
        }
    } else {
        let rx = a.cx.rem_euclid(3); // 1 or 2
        let rz_a = a.cz.rem_euclid(3); // 0, 1, or 2
        let sx = a.cx.div_euclid(3);
        match (rx, rz_a) {
            (1, 0) => (sx, a.cz.div_euclid(3), 1u16),  // Arterial(1,0) <-> SW(1,1) => SW_S
            (1, 1) => (sx, a.cz.div_euclid(3), 10u16), // SW(1,1) <-> NW(1,2)       => SW_NW
            (1, 2) => (sx, a.cz.div_euclid(3), 5u16),  // NW(1,2) <-> Arterial(1,3) => NW_N
            (2, 0) => (sx, a.cz.div_euclid(3), 2u16),  // Arterial(2,0) <-> SE(2,1) => SE_S
            (2, 1) => (sx, a.cz.div_euclid(3), 11u16), // SE(2,1) <-> NE(2,2)       => SE_NE
            (2, 2) => (sx, a.cz.div_euclid(3), 6u16),  // NE(2,2) <-> Arterial(2,3) => NE_N
            _ => return None,
        }
    };

    let mask = superblock_interior_mask(sx, sz, world_seed);
    if (mask & (1u16 << bit_idx)) != 0 {
        Some(RoadClass::CityStreet)
    } else {
        None
    }
}

/// Evaluates a quadratic Bezier point at `t in [0, 1]`.
#[inline]
fn quad_bezier(p0: Vec3, p1: Vec3, p2: Vec3, t: f32) -> Vec3 {
    let u = 1.0 - t;
    p0 * (u * u) + p1 * (2.0 * u * t) + p2 * (t * t)
}

impl ChunkRoadLayout {
    /// Deterministically generates the complete Road Graph node, arms, crosswalks & lane splines
    /// for chunk `coord` in O(1) time.
    pub fn generate(coord: ChunkCoord, world_seed: u64) -> Self {
        let center = coord.world_center();
        let half_chunk = CHUNK_SIZE_M * 0.5;

        let mut raw_arms: Vec<(CardinalDir, RoadClass)> = Vec::with_capacity(4);
        let mut arm_mask = 0u8;
        let mut max_asphalt_hw = 5.5_f32;

        for dir in CardinalDir::ALL {
            if let Some(class) = edge_road_class(coord, dir, world_seed) {
                arm_mask |= dir.bit();
                max_asphalt_hw = max_asphalt_hw.max(class.asphalt_half_width());
                raw_arms.push((dir, class));
            }
        }

        let kind = IntersectionKind::from_arm_mask(arm_mask);
        let has_traffic_signal = matches!(
            kind,
            IntersectionKind::TJunction3Way | IntersectionKind::Crossroad4Way
        );
        // Hub core spans the widest connected road asphalt width (+1.0m corner chamfer apron)
        let hub_half_extent = max_asphalt_hw + 1.0;

        let mut arms = Vec::with_capacity(raw_arms.len());
        for (dir, road_class) in raw_arms {
            let unit = dir.unit_vec();
            let hw = road_class.asphalt_half_width();
            let sw = road_class.sidewalk_width();
            let border_point = center + unit * half_chunk;
            let cw_center_dist = hub_half_extent + CROSSWALK_DEPTH_M * 0.5 + 0.6;
            let stop_line_dist = hub_half_extent + CROSSWALK_DEPTH_M + 1.8;

            // Stop line center on the incoming side of this arm
            let incoming_travel = -unit;
            let incoming_lat = traffic_lateral_vec(incoming_travel);
            let stop_line_pos =
                center + unit * stop_line_dist + incoming_lat * (hw * 0.5);

            arms.push(RoadArm {
                dir,
                road_class,
                asphalt_half_width: hw,
                sidewalk_width: sw,
                lanes_per_dir: road_class.lanes_per_dir(),
                speed_limit_kmh: road_class.speed_limit_kmh(),
                border_point,
                stop_line_dist_from_center: stop_line_dist,
                stop_line_pos,
                crosswalk: CrosswalkZone {
                    center: center + unit * cw_center_dist,
                    half_width: hw - 0.35,
                    half_depth: CROSSWALK_DEPTH_M * 0.5,
                    arm_dir: dir,
                },
                signal_axis: dir.signal_axis(),
            });
        }

        let lanes = Self::build_lane_splines(center, kind, has_traffic_signal, &arms);

        Self {
            coord,
            kind,
            arm_mask,
            hub_half_extent,
            has_traffic_signal,
            arms,
            lanes,
        }
    }

    fn build_lane_splines(
        center: Vec3,
        kind: IntersectionKind,
        has_traffic_signal: bool,
        arms: &[RoadArm],
    ) -> Vec<LaneSpline> {
        let mut lanes = Vec::with_capacity(arms.len() * 4);
        let mut next_id = 0u16;

        for in_arm in arms {
            let in_dir = in_arm.dir;
            let in_travel = -in_dir.unit_vec();
            let in_lat = traffic_lateral_vec(in_travel);

            for out_arm in arms {
                let out_dir = out_arm.dir;
                if out_dir == in_dir {
                    continue; // No U-turns inside intersection core
                }
                let out_travel = out_dir.unit_vec();
                let out_lat = traffic_lateral_vec(out_travel);

                let num_in = in_arm.lanes_per_dir;
                let num_out = out_arm.lanes_per_dir;
                let is_straight = out_dir == in_dir.opposite();

                for in_lane in 0..num_in {
                    // Match lane count cleanly when merging between 2-lane arterial and 1-lane side street
                    let out_lane = in_lane.min(num_out.saturating_sub(1));
                    let in_off = in_arm.road_class.lane_center_offset(in_lane);
                    let out_off = out_arm.road_class.lane_center_offset(out_lane);

                    // Exact border points guaranteeing 0.000mm continuity with adjacent chunks!
                    let p_entry = in_arm.border_point + in_lat * in_off;
                    let p_exit = out_arm.border_point + out_lat * out_off;
                    let p_stop = center
                        + in_dir.unit_vec() * in_arm.stop_line_dist_from_center
                        + in_lat * in_off;
                    let p_out_clear = center
                        + out_dir.unit_vec() * out_arm.stop_line_dist_from_center
                        + out_lat * out_off;

                    let mut waypoints = Vec::with_capacity(10);
                    waypoints.push(p_entry);
                    waypoints.push(p_entry.lerp(p_stop, 0.5));
                    let stop_idx = waypoints.len();
                    waypoints.push(p_stop);

                    if is_straight && (in_off - out_off).abs() < 0.05 {
                        waypoints.push(p_stop.lerp(p_out_clear, 0.5));
                        waypoints.push(p_out_clear);
                    } else {
                        // Compute clean intersection corner control point where entry & exit lane lines meet
                        let corner_ctrl = center + in_lat * in_off + out_lat * out_off;
                        let steps = if kind == IntersectionKind::Corner2Way { 6 } else { 5 };
                        for s in 1..=steps {
                            let t = (s as f32) / (steps as f32);
                            waypoints.push(quad_bezier(p_stop, corner_ctrl, p_out_clear, t));
                        }
                    }

                    waypoints.push(p_out_clear.lerp(p_exit, 0.5));
                    waypoints.push(p_exit);

                    let speed_limit = in_arm
                        .speed_limit_kmh
                        .min(out_arm.speed_limit_kmh)
                        * if is_straight { 1.0 } else { 0.65 };

                    lanes.push(LaneSpline {
                        id: next_id,
                        entry_dir: in_dir,
                        exit_dir: out_dir,
                        entry_lane: in_lane,
                        exit_lane: out_lane,
                        speed_limit_kmh: speed_limit,
                        stop_line_waypoint_idx: if has_traffic_signal { Some(stop_idx) } else { None },
                        signal_axis: if has_traffic_signal {
                            Some(in_arm.signal_axis)
                        } else {
                            None
                        },
                        waypoints,
                    });
                    next_id += 1;
                }
            }
        }

        lanes
    }

    #[inline]
    pub fn has_arm(&self, dir: CardinalDir) -> bool {
        (self.arm_mask & dir.bit()) != 0
    }

    pub fn arm(&self, dir: CardinalDir) -> Option<&RoadArm> {
        self.arms.iter().find(|a| a.dir == dir)
    }

    /// Returns `true` if world position `pos` falls inside any road asphalt + footpath corridor
    /// (plus optional extra clearance `margin` in meters). Used by building/tree/stall placement!
    pub fn corridor_contains_point(&self, pos: Vec3, margin: f32) -> bool {
        let center = self.coord.world_center();
        let dx = pos.x - center.x;
        let dz = pos.z - center.z;
        let hub = self.hub_half_extent + 3.5 + margin;
        if dx.abs() <= hub && dz.abs() <= hub {
            return true;
        }
        for arm in &self.arms {
            let w = arm.asphalt_half_width + arm.sidewalk_width + margin;
            let hit = match arm.dir {
                CardinalDir::North => dz >= 0.0 && dx.abs() <= w,
                CardinalDir::South => dz <= 0.0 && dx.abs() <= w,
                CardinalDir::East => dx >= 0.0 && dz.abs() <= w,
                CardinalDir::West => dx <= 0.0 && dz.abs() <= w,
            };
            if hit {
                return true;
            }
        }
        false
    }

    /// Returns all outgoing lane splines starting from `(entry_dir, entry_lane)`.
    pub fn lanes_from(&self, entry_dir: CardinalDir, entry_lane: u8) -> Vec<&LaneSpline> {
        self.lanes
            .iter()
            .filter(|l| l.entry_dir == entry_dir && l.entry_lane == entry_lane)
            .collect()
    }
}

/// Cached multi-chunk road network manager + A* shortest-path planner for Police Pursuit & GPS Nav!
pub struct RoadGraph {
    pub world_seed: u64,
    layouts: HashMap<ChunkCoord, ChunkRoadLayout>,
}

impl RoadGraph {
    pub fn new(world_seed: u64) -> Self {
        Self {
            world_seed,
            layouts: HashMap::with_capacity(64),
        }
    }

    pub fn clear(&mut self, new_seed: u64) {
        self.layouts.clear();
        self.world_seed = new_seed;
    }

    pub fn get_or_generate(&mut self, coord: ChunkCoord) -> &ChunkRoadLayout {
        let seed = self.world_seed;
        self.layouts
            .entry(coord)
            .or_insert_with(|| ChunkRoadLayout::generate(coord, seed))
    }

    pub fn remove_chunk(&mut self, coord: ChunkCoord) {
        self.layouts.remove(&coord);
    }

    pub fn cached_chunk_count(&self) -> usize {
        self.layouts.len()
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    coord: ChunkCoord,
    g_cost: i32,
    f_cost: i32,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_cost
            .cmp(&self.f_cost)
            .then_with(|| other.g_cost.cmp(&self.g_cost))
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Stateless A* shortest-path router over the infinite Dhaka road graph (used by Police AI & GPS!).
/// Prefers faster Arterial Boulevards (`cost 10`) over narrower City Streets (`cost 14`).
pub fn find_chunk_path_astar(
    start: ChunkCoord,
    goal: ChunkCoord,
    world_seed: u64,
    max_expansions: usize,
) -> Option<Vec<ChunkCoord>> {
    if start == goal {
        return Some(vec![start]);
    }
    let heuristic = |c: ChunkCoord| -> i32 {
        ((c.cx - goal.cx).abs() + (c.cz - goal.cz).abs()) * 10
    };

    let mut open = BinaryHeap::new();
    let mut g_scores: HashMap<ChunkCoord, i32> = HashMap::new();
    let mut came_from: HashMap<ChunkCoord, ChunkCoord> = HashMap::new();

    g_scores.insert(start, 0);
    open.push(AStarNode {
        coord: start,
        g_cost: 0,
        f_cost: heuristic(start),
    });

    let mut expansions = 0usize;
    while let Some(curr) = open.pop() {
        if curr.coord == goal {
            let mut path = vec![goal];
            let mut cursor = goal;
            while let Some(&prev) = came_from.get(&cursor) {
                path.push(prev);
                cursor = prev;
            }
            path.reverse();
            return Some(path);
        }
        expansions += 1;
        if expansions > max_expansions {
            return None;
        }
        if curr.g_cost > *g_scores.get(&curr.coord).unwrap_or(&i32::MAX) {
            continue;
        }

        for dir in CardinalDir::ALL {
            let Some(road_class) = edge_road_class(curr.coord, dir, world_seed) else {
                continue;
            };
            let next = dir.neighbor(curr.coord);
            let step_cost = match road_class {
                RoadClass::ArterialBoulevard => 10,
                RoadClass::CityStreet => 14,
            };
            let tentative_g = curr.g_cost + step_cost;
            if tentative_g < *g_scores.get(&next).unwrap_or(&i32::MAX) {
                came_from.insert(next, curr.coord);
                g_scores.insert(next, tentative_g);
                open.push(AStarNode {
                    coord: next,
                    g_cost: tentative_g,
                    f_cost: tentative_g + heuristic(next),
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    #[test]
    fn road_graph_guarantees_border_symmetry_zero_dead_ends_and_diverse_2_3_4_way_junctions() {
        let seed = 2026_u64;
        let mut counts = HashMap::<IntersectionKind, usize>::new();

        // Inspect a 15x15 chunk Dhaka metro area (225 chunks = 3.68 km²)
        for cz in -7..=7 {
            for cx in -7..=7 {
                let c = ChunkCoord::new(cx, cz);
                let layout = ChunkRoadLayout::generate(c, seed);
                assert!(
                    layout.arms.len() >= 2,
                    "Dead-end detected at {:?} (degree {})",
                    c,
                    layout.arms.len()
                );
                assert!(!layout.lanes.is_empty(), "Chunk {:?} must generate valid lane splines", c);
                *counts.entry(layout.kind).or_default() += 1;

                // Verify strict border symmetry & < 1mm lane-spline stitching with all 4 neighbors!
                for dir in CardinalDir::ALL {
                    let nb = dir.neighbor(c);
                    let my_edge = edge_road_class(c, dir, seed);
                    let nb_edge = edge_road_class(nb, dir.opposite(), seed);
                    assert_eq!(
                        my_edge, nb_edge,
                        "Asymmetric road edge between {:?} ({:?}) and {:?}",
                        c, dir, nb
                    );

                    if my_edge.is_some() {
                        let nb_layout = ChunkRoadLayout::generate(nb, seed);
                        let my_arm = layout.arm(dir).expect("arm must exist");
                        let nb_arm = nb_layout.arm(dir.opposite()).expect("neighbor arm must exist");
                        assert!((my_arm.border_point - nb_arm.border_point).length() < 1e-4);
                        assert_eq!(my_arm.lanes_per_dir, nb_arm.lanes_per_dir);

                        // Every outgoing lane exiting `c` via `dir` must stitch millimeter-exact to
                        // an incoming lane in `nb` entering via `dir.opposite()` on the same lane index!
                        for out_lane in layout.lanes.iter().filter(|l| l.exit_dir == dir) {
                            let end_pt = *out_lane.waypoints.last().unwrap();
                            let matching_in = nb_layout
                                .lanes
                                .iter()
                                .find(|nl| {
                                    nl.entry_dir == dir.opposite()
                                        && nl.entry_lane == out_lane.exit_lane
                                })
                                .expect("neighbor must have matching incoming lane");
                            let start_pt = *matching_in.waypoints.first().unwrap();
                            assert!(
                                (end_pt - start_pt).length() < 1e-3,
                                "Lane spline seam mismatch between {:?} and {:?}: {:?}",
                                c,
                                nb,
                                (end_pt - start_pt).length()
                            );
                        }
                    }
                }
            }
        }

        // Verify spawn block (0, 0) is a grand 4-way Dhaka Commercial crossroad
        assert_eq!(
            ChunkRoadLayout::generate(ChunkCoord::new(0, 0), seed).kind,
            IntersectionKind::Crossroad4Way
        );
        // Verify Park Field (1, 0) right next to spawn is a 3-way T-junction!
        assert_eq!(
            ChunkRoadLayout::generate(ChunkCoord::new(1, 0), seed).kind,
            IntersectionKind::TJunction3Way
        );
        // Verify ALL 4 junction topologies appear naturally across the city!
        assert!(counts.get(&IntersectionKind::Straight2Way).copied().unwrap_or(0) >= 10);
        assert!(counts.get(&IntersectionKind::Corner2Way).copied().unwrap_or(0) >= 5);
        assert!(counts.get(&IntersectionKind::TJunction3Way).copied().unwrap_or(0) >= 20);
        assert!(counts.get(&IntersectionKind::Crossroad4Way).copied().unwrap_or(0) >= 20);
    }

    #[test]
    fn road_graph_is_globally_connected_and_astar_routes_every_chunk_legally() {
        let seed = 2026_u64;
        let start = ChunkCoord::new(0, 0);

        // BFS inside the 11x11 box [-5..=5]^2 (121 chunks) must reach ALL 121 chunks!
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        visited.insert(start);
        queue.push_back(start);

        while let Some(curr) = queue.pop_front() {
            for dir in CardinalDir::ALL {
                if edge_road_class(curr, dir, seed).is_some() {
                    let nb = dir.neighbor(curr);
                    if nb.cx.abs() <= 5 && nb.cz.abs() <= 5 && visited.insert(nb) {
                        queue.push_back(nb);
                    }
                }
            }
        }
        assert_eq!(visited.len(), 121, "Every chunk in the 11x11 city must be road-reachable from (0,0)!");

        // Police A* shortest-path routing test across arbitrary odd/even endpoints
        let goal = ChunkCoord::new(5, -3);
        let path = find_chunk_path_astar(start, goal, seed, 512)
            .expect("A* must always find a connected road route");
        assert_eq!(*path.first().unwrap(), start);
        assert_eq!(*path.last().unwrap(), goal);
        for seg in path.windows(2) {
            let dx = seg[1].cx - seg[0].cx;
            let dz = seg[1].cz - seg[0].cz;
            let dir = match (dx, dz) {
                (0, 1) => CardinalDir::North,
                (1, 0) => CardinalDir::East,
                (0, -1) => CardinalDir::South,
                (-1, 0) => CardinalDir::West,
                _ => panic!("Non-adjacent A* step: {:?} -> {:?}", seg[0], seg[1]),
            };
            assert!(
                edge_road_class(seg[0], dir, seed).is_some(),
                "A* traversed non-existent road edge {:?} -> {:?}",
                seg[0],
                seg[1]
            );
        }
    }

    #[test]
    fn lane_splines_keep_opposite_traffic_separated_and_corridor_check_clears_building_lots() {
        let layout = ChunkRoadLayout::generate(ChunkCoord::new(0, 0), 2026);
        // Opposite N->S and S->N traffic at the chunk center must be separated by >= 4.5m!
        let ns = layout
            .lanes
            .iter()
            .find(|l| l.entry_dir == CardinalDir::North && l.exit_dir == CardinalDir::South && l.entry_lane == 0)
            .unwrap();
        let sn = layout
            .lanes
            .iter()
            .find(|l| l.entry_dir == CardinalDir::South && l.exit_dir == CardinalDir::North && l.entry_lane == 0)
            .unwrap();
        let (p_ns, _) = ns.sample(0.5);
        let (p_sn, _) = sn.sample(0.5);
        assert!(p_ns.distance(p_sn) >= 4.5, "Opposing lanes too close: {}", p_ns.distance(p_sn));

        // Building quadrant center (+34, 0, +34) must stay completely clear of the road corridor!
        let center = ChunkCoord::new(0, 0).world_center();
        assert!(layout.corridor_contains_point(center, 0.0));
        assert!(!layout.corridor_contains_point(center + Vec3::new(34.0, 0.0, 34.0), 1.0));
    }
}
