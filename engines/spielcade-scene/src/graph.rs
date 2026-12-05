//! Hierarchical Transform Scene Graph for Multi-Part Vehicles, Articulated Props & Worlds.

use glam::{Mat4, Quat, Vec3};

use crate::aabb::Aabb;

#[derive(Clone, Debug)]
pub struct SceneNode {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub local_pos: Vec3,
    pub local_rot: Quat,
    pub local_scale: Vec3,
    pub world_matrix: Mat4,
    pub local_aabb: Option<Aabb>,
    pub world_aabb: Option<Aabb>,
    pub render_obj: Option<usize>,
    pub visible: bool,
    dirty: bool,
}

impl SceneNode {
    #[inline]
    pub fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.local_scale, self.local_rot, self.local_pos)
    }
}

#[derive(Default, Debug)]
pub struct SceneGraph {
    nodes: Vec<SceneNode>,
}

impl SceneGraph {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        parent: Option<usize>,
        local_pos: Vec3,
        local_rot: Quat,
        local_scale: Vec3,
    ) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(SceneNode {
            name: name.into(),
            parent,
            children: Vec::new(),
            local_pos,
            local_rot,
            local_scale,
            world_matrix: Mat4::IDENTITY,
            local_aabb: None,
            world_aabb: None,
            render_obj: None,
            visible: true,
            dirty: true,
        });
        if let Some(p) = parent {
            if let Some(p_node) = self.nodes.get_mut(p) {
                p_node.children.push(idx);
            }
        }
        idx
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, idx: usize) -> Option<&SceneNode> {
        self.nodes.get(idx)
    }

    pub fn find_by_name(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    pub fn bind_render_object(&mut self, node_idx: usize, render_obj: usize, local_aabb: Aabb) {
        if let Some(n) = self.nodes.get_mut(node_idx) {
            n.render_obj = Some(render_obj);
            n.local_aabb = Some(local_aabb);
            n.dirty = true;
        }
    }

    pub fn set_local_trs(&mut self, node_idx: usize, pos: Vec3, rot: Quat, scale: Vec3) {
        if let Some(n) = self.nodes.get_mut(node_idx) {
            n.local_pos = pos;
            n.local_rot = rot;
            n.local_scale = scale;
            n.dirty = true;
        }
    }

    pub fn set_visible(&mut self, node_idx: usize, visible: bool) {
        if let Some(n) = self.nodes.get_mut(node_idx) {
            n.visible = visible;
        }
    }

    /// Propagates dirty local transforms down the parent-child hierarchy into world matrices & AABBs.
    pub fn propagate_transforms(&mut self) {
        let roots: Vec<usize> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| if n.parent.is_none() { Some(i) } else { None })
            .collect();

        for r in roots {
            self.propagate_recursive(r, Mat4::IDENTITY, false);
        }
    }

    fn propagate_recursive(&mut self, idx: usize, parent_world: Mat4, parent_dirty: bool) {
        let is_dirty = parent_dirty || self.nodes[idx].dirty;
        let world = if is_dirty {
            let w = parent_world * self.nodes[idx].local_matrix();
            self.nodes[idx].world_matrix = w;
            if let Some(la) = self.nodes[idx].local_aabb {
                self.nodes[idx].world_aabb = Some(la.transformed(w));
            }
            self.nodes[idx].dirty = false;
            w
        } else {
            self.nodes[idx].world_matrix
        };

        let children = self.nodes[idx].children.clone();
        for c in children {
            self.propagate_recursive(c, world, is_dirty);
        }
    }
}
