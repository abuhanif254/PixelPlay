pub mod aabb;
pub mod gltf;
pub mod graph;

pub use aabb::{Aabb, Frustum};
pub use gltf::{load_glb_scene, GlbCollider, GlbMaterial, GlbMesh, GlbNode, GlbPrimitive, GlbScene, GlbVertex};
pub use graph::{SceneGraph, SceneNode};

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Quat, Vec3};

    #[test]
    fn frustum_culling_accepts_visible_and_rejects_behind_camera() {
        let view = Mat4::look_at_rh(Vec3::new(0.0, 2.0, -5.0), Vec3::new(0.0, 1.0, 10.0), Vec3::Y);
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), 16.0 / 9.0, 0.2, 120.0);
        let frustum = Frustum::from_view_proj(proj * view);

        let visible_box = Aabb {
            min: Vec3::new(-1.0, 0.0, 12.0),
            max: Vec3::new(1.0, 2.0, 14.0),
        };
        let behind_box = Aabb {
            min: Vec3::new(-1.0, 0.0, -40.0),
            max: Vec3::new(1.0, 2.0, -35.0),
        };
        let far_left_box = Aabb {
            min: Vec3::new(120.0, 0.0, 5.0),
            max: Vec3::new(125.0, 2.0, 10.0),
        };

        assert!(frustum.intersects_aabb(&visible_box));
        assert!(!frustum.intersects_aabb(&behind_box));
        assert!(!frustum.intersects_aabb(&far_left_box));
    }

    #[test]
    fn scene_graph_propagates_parent_child_transforms_and_aabbs() {
        let mut graph = SceneGraph::new();
        let chassis = graph.add_node("Chassis", None, Vec3::new(10.0, 1.0, 20.0), Quat::IDENTITY, Vec3::ONE);
        let wing = graph.add_node(
            "Active_Wing",
            Some(chassis),
            Vec3::new(0.0, 1.2, -2.0),
            Quat::from_rotation_x(-0.2),
            Vec3::ONE,
        );
        graph.bind_render_object(
            wing,
            42,
            Aabb {
                min: Vec3::new(-1.0, -0.1, -0.2),
                max: Vec3::new(1.0, 0.1, 0.2),
            },
        );
        graph.propagate_transforms();

        assert_eq!(graph.find_by_name("Active_Wing"), Some(wing));
        let w_pos = graph.node(wing).unwrap().world_matrix.w_axis.truncate();
        assert!((w_pos - Vec3::new(10.0, 2.2, 18.0)).length() < 1e-4);
        assert!(graph.node(wing).unwrap().world_aabb.unwrap().is_valid());
    }

    #[test]
    fn glb_loader_decodes_multi_node_hierarchy_materials_and_col_colliders() {
        // Build a minimal valid glTF 2.0 binary `.glb` in memory with Chassis -> Active_Wing + Chassis_COL
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let indices: [u16; 3] = [0, 1, 2];

        let mut bin = Vec::new();
        for p in &positions {
            for f in p {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        let idx_offset = bin.len();
        for i in &indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":{},"byteLength":6}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}}],"materials":[{{"name":"Carbon","pbrMetallicRoughness":{{"baseColorFactor":[0.1,0.12,0.16,1.0],"metallicFactor":0.4,"roughnessFactor":0.25}}}}],"meshes":[{{"name":"AeroMesh","primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}],"nodes":[{{"name":"Chassis","translation":[0,1,0],"children":[1,2]}},{{"name":"Active_Wing","mesh":0,"translation":[0,1.2,-2.1]}},{{"name":"Chassis_COL","mesh":0,"translation":[0,0.5,0]}}]}}"#,
            bin.len(),
            idx_offset
        );
        let mut json_bytes = json.into_bytes();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total_len);
        glb.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        glb.extend_from_slice(&bin);

        let scene = load_glb_scene(&glb).expect("Valid GLB must decode");
        assert_eq!(scene.meshes.len(), 1);
        assert_eq!(scene.materials.len(), 1);
        assert_eq!(scene.materials[0].name, "Carbon");
        assert_eq!(scene.nodes.len(), 3);
        assert_eq!(scene.colliders.len(), 1);
        assert_eq!(scene.colliders[0].name, "Chassis_COL");

        let wing = scene.find_node("Active_Wing").unwrap();
        let w_pos = wing.world_matrix.w_axis.truncate();
        assert!((w_pos - Vec3::new(0.0, 2.2, -2.1)).length() < 1e-4);
    }

    #[test]
    fn real_baked_cyber_canyon_glb_packs_decode_cleanly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/cyber-canyon-drift/models");
        let car_path = root.join("vx09_hypercar.glb");
        let props_path = root.join("canyon_props.glb");
        if !car_path.exists() || !props_path.exists() {
            // Fresh CI clones without generated `assets-raw/` still pass cleanly via synthetic GLB test above.
            return;
        }

        let car_bytes = std::fs::read(&car_path).expect("read vx09_hypercar.glb");
        let car_scene = load_glb_scene(&car_bytes).expect("vx09_hypercar.glb must decode cleanly");
        assert!(car_scene.mesh_by_node_name("Active_Wing").is_some());
        assert!(car_scene.mesh_by_node_name("Brake_Disc").is_some());
        assert!(car_scene.mesh_by_node_name("Rim").is_some());
        assert!(
            car_scene.colliders.iter().any(|c| c.name == "Chassis_COL"),
            "vx09_hypercar.glb must expose Chassis_COL collider"
        );

        let props_bytes = std::fs::read(&props_path).expect("read canyon_props.glb");
        let props_scene = load_glb_scene(&props_bytes).expect("canyon_props.glb must decode cleanly");
        assert!(props_scene.mesh_by_node_name("Chevron_Sign").is_some());
        assert!(props_scene.mesh_by_node_name("Tunnel_Arch").is_some());
        assert!(props_scene.mesh_by_node_name("Bridge_Pylon").is_some());
        assert!(props_scene.mesh_by_node_name("Bollard_Dynamic").is_some());
        assert!(
            props_scene.colliders.iter().any(|c| c.name == "Tunnel_Arch_COL"),
            "canyon_props.glb must expose Tunnel_Arch_COL collider"
        );
    }

    #[test]
    fn real_baked_dhaka_buildings_glb_decodes_all_6_architectural_nodes_and_colliders() {
        let bldg_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_buildings.glb");
        if !bldg_path.exists() {
            return;
        }
        let bytes = std::fs::read(&bldg_path).expect("read dhaka_buildings.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_buildings.glb must decode cleanly");

        for expected_node in [
            "Dhaka_Apartment",
            "Shopping_Mall",
            "Mall_Atrium_Glass",
            "Corner_Shop_Large",
            "Corner_Shop_Small",
            "Dhaka_Police_Thana",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_buildings.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        for expected_col in [
            "Dhaka_Apartment_COL",
            "Shopping_Mall_COL",
            "Corner_Shop_Large_COL",
            "Corner_Shop_Small_COL",
            "Dhaka_Police_Thana_COL",
        ] {
            assert!(
                scene.colliders.iter().any(|c| c.name == expected_col),
                "dhaka_buildings.glb missing collider {expected_col}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_street_life_glb_decodes_all_9_props_and_colliders() {
        let street_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_street_life.glb");
        if !street_path.exists() {
            return;
        }
        let bytes = std::fs::read(&street_path).expect("read dhaka_street_life.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_street_life.glb must decode cleanly");

        for expected_node in [
            "Pan_Tea_Stall",
            "Street_Food_Cart",
            "Roadside_Billboard",
            "Roadside_Banner",
            "Park_Bench",
            "Traffic_Signal_Pole",
            "Tree_Krishnachura",
            "Tree_Banyan",
            "Tree_Palm",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_street_life.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        for expected_col in [
            "Pan_Tea_Stall_COL",
            "Street_Food_Cart_COL",
            "Roadside_Billboard_COL",
            "Park_Bench_COL",
            "Traffic_Signal_Pole_COL",
        ] {
            assert!(
                scene.colliders.iter().any(|c| c.name == expected_col),
                "dhaka_street_life.glb missing collider {expected_col}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_parks_glb_decodes_all_8_park_landmarks_and_colliders() {
        let parks_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_parks.glb");
        if !parks_path.exists() {
            return;
        }
        let bytes = std::fs::read(&parks_path).expect("read dhaka_parks.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_parks.glb must decode cleanly");

        for expected_node in [
            "Football_Goalpost",
            "Cricket_Pitch_Set",
            "Park_Boundary_Wall",
            "Park_Gazebo",
            "Boulevard_Median_Island",
            "Dhaka_Utility_Pole",
            "Bus_Stop_Shelter",
            "Dhaka_Clock_Tower",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_parks.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        for expected_col in [
            "Football_Goalpost_COL",
            "Park_Boundary_Wall_COL",
            "Park_Gazebo_COL",
            "Dhaka_Utility_Pole_COL",
            "Bus_Stop_Shelter_COL",
            "Dhaka_Clock_Tower_COL",
        ] {
            assert!(
                scene.colliders.iter().any(|c| c.name == expected_col),
                "dhaka_parks.glb missing collider {expected_col}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_cockpit_glb_decodes_interior_wheel_and_driver() {
        let cockpit_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_cockpit.glb");
        if !cockpit_path.exists() {
            return;
        }
        let bytes = std::fs::read(&cockpit_path).expect("read dhaka_cockpit.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_cockpit.glb must decode cleanly");

        for expected_node in [
            "Car_Interior_Cockpit",
            "Steering_Wheel",
            "Seated_Driver_Body",
            "Seated_Driver_Hands",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_cockpit.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_protagonist_glb_decodes_5_articulated_limbs_and_capsule_collider() {
        let protag_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_protagonist.glb");
        if !protag_path.exists() {
            return;
        }
        let bytes = std::fs::read(&protag_path).expect("read dhaka_protagonist.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_protagonist.glb must decode cleanly");

        for expected_node in [
            "Player_Torso_Head",
            "Player_Arm_L",
            "Player_Arm_R",
            "Player_Leg_L",
            "Player_Leg_R",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_protagonist.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        assert!(
            scene.colliders.iter().any(|c| c.name == "Player_Capsule_COL"),
            "dhaka_protagonist.glb missing Player_Capsule_COL"
        );
    }

    #[test]
    fn real_baked_dhaka_vehicles_glb_decodes_all_9_dhaka_vehicles_and_colliders() {
        let fleet_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_vehicles.glb");
        if !fleet_path.exists() {
            return;
        }
        let bytes = std::fs::read(&fleet_path).expect("read dhaka_vehicles.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_vehicles.glb must decode cleanly");

        for expected_node in [
            "Vehicle_Cng_Auto",
            "Vehicle_Cycle_Rickshaw",
            "Vehicle_City_Bus",
            "Vehicle_Police_Suv",
            "Vehicle_City_Sedan",
            "Vehicle_Hatchback",
            "Vehicle_Bicycle",
            "Vehicle_Motorbike",
            "Vehicle_Microbus",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_vehicles.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        for expected_col in [
            "Vehicle_Cng_Auto_COL",
            "Vehicle_Cycle_Rickshaw_COL",
            "Vehicle_City_Bus_COL",
            "Vehicle_Police_Suv_COL",
            "Vehicle_City_Sedan_COL",
            "Vehicle_Hatchback_COL",
            "Vehicle_Bicycle_COL",
            "Vehicle_Motorbike_COL",
            "Vehicle_Microbus_COL",
        ] {
            assert!(
                scene.colliders.iter().any(|c| c.name == expected_col),
                "dhaka_vehicles.glb missing collider {expected_col}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_nature_hd_glb_decodes_all_9_nature_models_and_colliders() {
        let nature_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_nature_hd.glb");
        if !nature_path.exists() {
            return;
        }
        let bytes = std::fs::read(&nature_path).expect("read dhaka_nature_hd.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_nature_hd.glb must decode cleanly");

        for expected_node in [
            "Tree_Mango_Banyan_HD",
            "Tree_Krishnachura_HD",
            "Tree_Coconut_Palm_HD",
            "Tree_Jungle_Canopy_HD",
            "Jungle_Bamboo_Grove",
            "Field_Banana_Shrub_Cluster",
            "Mountain_Peak_Ridge",
            "Coastal_Beach_Boat_Props",
            "Bird_Sky_Flock",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_nature_hd.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
        }
        for expected_col in [
            "Tree_Mango_Banyan_HD_COL",
            "Tree_Krishnachura_HD_COL",
            "Tree_Coconut_Palm_HD_COL",
            "Tree_Jungle_Canopy_HD_COL",
            "Jungle_Bamboo_Grove_COL",
            "Mountain_Peak_Ridge_COL",
            "Coastal_Beach_Boat_Props_COL",
        ] {
            assert!(
                scene.colliders.iter().any(|c| c.name == expected_col),
                "dhaka_nature_hd.glb missing collider {expected_col}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_world_buildings_glb_decodes_all_8_buildings_and_colliders() {
        let arch_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_world_buildings.glb");
        if !arch_path.exists() {
            return;
        }
        let bytes = std::fs::read(&arch_path).expect("read dhaka_world_buildings.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_world_buildings.glb must decode cleanly");

        for expected_node in [
            "Town_Glass_Skyscraper",
            "Town_Terrace_Midrise",
            "Market_Haat_Arcade",
            "Heritage_Mosque_Landmark",
            "Village_Tin_Bari",
            "Village_Bamboo_Cottage",
            "Field_Farmhouse_Barn",
            "Beach_Resort_Cabana",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_world_buildings.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
            let col_name = format!("{expected_node}_COL");
            assert!(
                scene.colliders.iter().any(|c| c.name == col_name),
                "dhaka_world_buildings.glb missing collider {col_name}"
            );
        }
    }

    #[test]
    fn real_baked_dhaka_citizens_glb_decodes_all_4_archetypes_and_colliders() {
        let cit_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets-raw/dhaka-horizon/models/dhaka_citizens.glb");
        if !cit_path.exists() {
            return;
        }
        let bytes = std::fs::read(&cit_path).expect("read dhaka_citizens.glb");
        let scene = load_glb_scene(&bytes).expect("dhaka_citizens.glb must decode cleanly");

        for expected_node in [
            "Citizen_Urban_Walker",
            "Citizen_Traditional_Local",
            "Citizen_Market_Vendor",
            "Citizen_Field_Youth",
        ] {
            let mesh = scene
                .mesh_by_node_name(expected_node)
                .unwrap_or_else(|| panic!("dhaka_citizens.glb missing node {expected_node}"));
            assert!(
                !mesh.primitives.is_empty() && !mesh.primitives[0].vertices.is_empty(),
                "Node {expected_node} must contain triangulated mesh geometry"
            );
            let col_name = format!("{expected_node}_COL");
            assert!(
                scene.colliders.iter().any(|c| c.name == col_name),
                "dhaka_citizens.glb missing collider {col_name}"
            );
        }
    }
}
