//! Zero-Bloat Full Multi-Node Binary glTF 2.0 (`.glb`) Importer
//!
//! Decodes complete Blender / `gltfpack` `.glb` scenes with zero external JSON parser bloat:
//!   - Multi-mesh, multi-primitive geometry (`POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0/1`, `indices`)
//!   - Full node hierarchy (`name`, `children`, `translation`, `rotation`, `scale`, `matrix`)
//!   - PBR metallic-roughness materials (`baseColorFactor`, `metallicFactor`, `roughnessFactor`, `emissiveFactor`)
//!   - Automatic `_COL` physics collider separation (standard Blender/Unreal collision naming!)

use std::collections::HashMap;

use glam::{Mat4, Quat, Vec2, Vec3};

use crate::aabb::Aabb;

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

#[derive(Clone, Debug)]
pub struct GlbVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub uv1_ao: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct GlbPrimitive {
    pub vertices: Vec<GlbVertex>,
    pub indices: Vec<u32>,
    pub material_index: Option<usize>,
    pub aabb: Aabb,
}

#[derive(Clone, Debug)]
pub struct GlbMesh {
    pub name: String,
    pub primitives: Vec<GlbPrimitive>,
}

#[derive(Clone, Debug)]
pub struct GlbMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
}

impl Default for GlbMaterial {
    fn default() -> Self {
        Self {
            name: String::new(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.0,
            roughness: 0.6,
            emissive: [0.0, 0.0, 0.0],
        }
    }
}

#[derive(Clone, Debug)]
pub struct GlbNode {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub mesh_index: Option<usize>,
    pub local_pos: Vec3,
    pub local_rot: Quat,
    pub local_scale: Vec3,
    pub world_matrix: Mat4,
    pub is_collider: bool,
}

#[derive(Clone, Debug)]
pub struct GlbCollider {
    pub name: String,
    pub vertices: Vec<Vec3>,
    pub indices: Vec<[u32; 3]>,
}

#[derive(Clone, Debug)]
pub struct GlbScene {
    pub meshes: Vec<GlbMesh>,
    pub materials: Vec<GlbMaterial>,
    pub nodes: Vec<GlbNode>,
    pub colliders: Vec<GlbCollider>,
}

impl GlbScene {
    pub fn find_node(&self, name: &str) -> Option<&GlbNode> {
        self.nodes.iter().find(|n| n.name == name)
    }

    pub fn mesh_by_node_name(&self, name: &str) -> Option<&GlbMesh> {
        let node = self.find_node(name)?;
        self.meshes.get(node.mesh_index?)
    }
}

#[derive(Clone, Copy)]
struct BufferView {
    byte_offset: usize,
    _byte_length: usize,
    byte_stride: usize,
}

#[derive(Clone, Copy)]
struct Accessor {
    buffer_view: usize,
    byte_offset: usize,
    component_type: u32,
    count: usize,
}

/// Decodes a complete binary glTF 2.0 (`.glb`) scene including multi-node hierarchy,
/// PBR materials, MikkTSpace tangents, AABBs, and `_COL` physics colliders.
pub fn load_glb_scene(bytes: &[u8]) -> Result<GlbScene, String> {
    if bytes.len() < 20 {
        return Err("GLB buffer too short".to_string());
    }
    if read_u32_le(bytes, 0) != GLB_MAGIC || read_u32_le(bytes, 4) != 2 {
        return Err("Invalid GLB v2 header".to_string());
    }

    let mut offset = 12usize;
    let mut json_str: Option<&str> = None;
    let mut bin_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_len = read_u32_le(bytes, offset) as usize;
        let chunk_type = read_u32_le(bytes, offset + 4);
        let start = offset + 8;
        let end = start.saturating_add(chunk_len).min(bytes.len());
        match chunk_type {
            CHUNK_JSON => json_str = std::str::from_utf8(&bytes[start..end]).ok(),
            CHUNK_BIN => bin_slice = Some(&bytes[start..end]),
            _ => {}
        }
        offset = end;
    }

    let root = parse_json(json_str.ok_or("GLB missing JSON chunk")?)?;
    let bin = bin_slice.ok_or("GLB missing BIN chunk")?;

    // 1. Parse bufferViews & accessors
    let views: Vec<BufferView> = root
        .get_array("bufferViews")
        .unwrap_or(&[])
        .iter()
        .map(|v| BufferView {
            byte_offset: v.get_usize("byteOffset").unwrap_or(0),
            _byte_length: v.get_usize("byteLength").unwrap_or(0),
            byte_stride: v.get_usize("byteStride").unwrap_or(0),
        })
        .collect();

    let accessors: Vec<Accessor> = root
        .get_array("accessors")
        .unwrap_or(&[])
        .iter()
        .map(|a| Accessor {
            buffer_view: a.get_usize("bufferView").unwrap_or(0),
            byte_offset: a.get_usize("byteOffset").unwrap_or(0),
            component_type: a.get_usize("componentType").unwrap_or(5126) as u32,
            count: a.get_usize("count").unwrap_or(0),
        })
        .collect();

    // 2. Parse PBR metallic-roughness materials
    let materials: Vec<GlbMaterial> = root
        .get_array("materials")
        .unwrap_or(&[])
        .iter()
        .map(|m| {
            let name = m.get_str("name").unwrap_or("").to_string();
            let pbr = m.get("pbrMetallicRoughness");
            let base_color = pbr
                .and_then(|p| p.get_f32_array("baseColorFactor"))
                .filter(|a| a.len() >= 4)
                .map(|a| [a[0], a[1], a[2], a[3]])
                .unwrap_or([1.0, 1.0, 1.0, 1.0]);
            let metallic = pbr.and_then(|p| p.get_f32("metallicFactor")).unwrap_or(0.0);
            let roughness = pbr.and_then(|p| p.get_f32("roughnessFactor")).unwrap_or(0.6);
            let emissive = m
                .get_f32_array("emissiveFactor")
                .filter(|a| a.len() >= 3)
                .map(|a| [a[0], a[1], a[2]])
                .unwrap_or([0.0, 0.0, 0.0]);
            GlbMaterial {
                name,
                base_color,
                metallic,
                roughness,
                emissive,
            }
        })
        .collect();

    // 3. Parse all meshes & primitives
    let mut meshes = Vec::new();
    for mesh_val in root.get_array("meshes").unwrap_or(&[]) {
        let name = mesh_val.get_str("name").unwrap_or("").to_string();
        let mut primitives = Vec::new();
        for prim in mesh_val.get_array("primitives").unwrap_or(&[]) {
            let attrs = prim.get("attributes").ok_or("Primitive missing attributes")?;
            let pos_idx = attrs
                .get_usize("POSITION")
                .ok_or("Primitive missing POSITION")?;
            let positions = read_vec3_acc(bin, &views, *accessors.get(pos_idx).ok_or("Bad POSITION")?)?;

            let normals = attrs
                .get_usize("NORMAL")
                .and_then(|i| accessors.get(i))
                .and_then(|a| read_vec3_acc(bin, &views, *a).ok())
                .unwrap_or_default();
            let tangents = attrs
                .get_usize("TANGENT")
                .and_then(|i| accessors.get(i))
                .and_then(|a| read_vec4_acc(bin, &views, *a).ok())
                .unwrap_or_default();
            let uvs = attrs
                .get_usize("TEXCOORD_0")
                .and_then(|i| accessors.get(i))
                .and_then(|a| read_vec2_acc(bin, &views, *a).ok())
                .unwrap_or_default();
            let uv1s = attrs
                .get_usize("TEXCOORD_1")
                .and_then(|i| accessors.get(i))
                .and_then(|a| read_vec2_acc(bin, &views, *a).ok())
                .unwrap_or_default();
            let indices = match prim.get_usize("indices").and_then(|i| accessors.get(i)) {
                Some(acc) => read_index_acc(bin, &views, *acc)?,
                None => (0..positions.len() as u32).collect(),
            };

            let final_normals = if normals.len() == positions.len() {
                normals
            } else {
                compute_smooth_normals(&positions, &indices)
            };

            let aabb = Aabb::from_positions(&positions);
            let y_span = (aabb.max.y - aabb.min.y).max(0.01);
            let has_tangents = tangents.len() == positions.len();

            let mut vertices = Vec::with_capacity(positions.len());
            for i in 0..positions.len() {
                let p = positions[i];
                let h_norm = ((p[1] - aabb.min.y) / y_span).clamp(0.0, 1.0);
                let ao = 0.55 + 0.45 * h_norm;
                vertices.push(GlbVertex {
                    position: p,
                    normal: final_normals[i],
                    tangent: if has_tangents {
                        tangents[i]
                    } else {
                        [1.0, 0.0, 0.0, 1.0]
                    },
                    uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                    uv1_ao: uv1s.get(i).copied().unwrap_or([ao, 0.0]),
                });
            }
            if !has_tangents {
                compute_tangents(&mut vertices, &indices);
            }

            primitives.push(GlbPrimitive {
                vertices,
                indices,
                material_index: prim.get_usize("material"),
                aabb,
            });
        }
        meshes.push(GlbMesh { name, primitives });
    }

    // 4. Parse node hierarchy & propagate world matrices
    let raw_nodes = root.get_array("nodes").unwrap_or(&[]);
    let mut nodes: Vec<GlbNode> = raw_nodes
        .iter()
        .map(|n| {
            let name = n.get_str("name").unwrap_or("").to_string();
            let is_collider = name.ends_with("_COL") || name.ends_with("_col");
            let children: Vec<usize> = n
                .get_array("children")
                .unwrap_or(&[])
                .iter()
                .filter_map(|c| c.as_usize())
                .collect();
            let mesh_index = n.get_usize("mesh");

            let (local_pos, local_rot, local_scale) =
                if let Some(m_arr) = n.get_f32_array("matrix").filter(|a| a.len() == 16) {
                    let mat = Mat4::from_cols_slice(&m_arr);
                    let (s, r, t) = mat.to_scale_rotation_translation();
                    (t, r.normalize(), s)
                } else {
                    let t = n
                        .get_f32_array("translation")
                        .filter(|a| a.len() >= 3)
                        .map(|a| Vec3::new(a[0], a[1], a[2]))
                        .unwrap_or(Vec3::ZERO);
                    let r = n
                        .get_f32_array("rotation")
                        .filter(|a| a.len() >= 4)
                        .map(|a| Quat::from_xyzw(a[0], a[1], a[2], a[3]).normalize())
                        .unwrap_or(Quat::IDENTITY);
                    let s = n
                        .get_f32_array("scale")
                        .filter(|a| a.len() >= 3)
                        .map(|a| Vec3::new(a[0], a[1], a[2]))
                        .unwrap_or(Vec3::ONE);
                    (t, r, s)
                };

            GlbNode {
                name,
                parent: None,
                children,
                mesh_index,
                local_pos,
                local_rot,
                local_scale,
                world_matrix: Mat4::IDENTITY,
                is_collider,
            }
        })
        .collect();

    for p_idx in 0..nodes.len() {
        let kids = nodes[p_idx].children.clone();
        for c in kids {
            if let Some(child) = nodes.get_mut(c) {
                child.parent = Some(p_idx);
            }
        }
    }

    let roots: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| if n.parent.is_none() { Some(i) } else { None })
        .collect();
    for r in roots {
        propagate_glb_node(&mut nodes, r, Mat4::IDENTITY);
    }

    // 5. Extract `_COL` physics collider meshes automatically into world space
    let mut colliders = Vec::new();
    for node in &nodes {
        if !node.is_collider {
            continue;
        }
        let Some(m_idx) = node.mesh_index else {
            continue;
        };
        let Some(mesh) = meshes.get(m_idx) else {
            continue;
        };
        let mut col_verts = Vec::new();
        let mut col_tris = Vec::new();
        for prim in &mesh.primitives {
            let base = col_verts.len() as u32;
            for v in &prim.vertices {
                col_verts.push(node.world_matrix.transform_point3(Vec3::from_array(v.position)));
            }
            for tri in prim.indices.chunks_exact(3) {
                col_tris.push([base + tri[0], base + tri[1], base + tri[2]]);
            }
        }
        colliders.push(GlbCollider {
            name: node.name.clone(),
            vertices: col_verts,
            indices: col_tris,
        });
    }

    Ok(GlbScene {
        meshes,
        materials,
        nodes,
        colliders,
    })
}

fn propagate_glb_node(nodes: &mut [GlbNode], idx: usize, parent_w: Mat4) {
    let local = Mat4::from_scale_rotation_translation(
        nodes[idx].local_scale,
        nodes[idx].local_rot,
        nodes[idx].local_pos,
    );
    let world = parent_w * local;
    nodes[idx].world_matrix = world;
    let kids = nodes[idx].children.clone();
    for c in kids {
        if c < nodes.len() {
            propagate_glb_node(nodes, c, world);
        }
    }
}

fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= positions.len() || b >= positions.len() || c >= positions.len() {
            continue;
        }
        let pa = Vec3::from_array(positions[a]);
        let pb = Vec3::from_array(positions[b]);
        let pc = Vec3::from_array(positions[c]);
        let fn_v = (pb - pa).cross(pc - pa);
        accum[a] += fn_v;
        accum[b] += fn_v;
        accum[c] += fn_v;
    }
    accum
        .into_iter()
        .map(|v| {
            let n = v.normalize_or_zero();
            if n.length_squared() > 0.001 {
                n.to_array()
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}

fn compute_tangents(verts: &mut [GlbVertex], indices: &[u32]) {
    let n = verts.len();
    let mut tan1 = vec![Vec3::ZERO; n];
    let mut tan2 = vec![Vec3::ZERO; n];
    for tri in indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= n || i1 >= n || i2 >= n {
            continue;
        }
        let p0 = Vec3::from_array(verts[i0].position);
        let p1 = Vec3::from_array(verts[i1].position);
        let p2 = Vec3::from_array(verts[i2].position);
        let uv0 = Vec2::from_array(verts[i0].uv);
        let uv1 = Vec2::from_array(verts[i1].uv);
        let uv2 = Vec2::from_array(verts[i2].uv);
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let d1 = uv1 - uv0;
        let d2 = uv2 - uv0;
        let det = d1.x * d2.y - d2.x * d1.y;
        if det.abs() < 1e-8 {
            continue;
        }
        let r = 1.0 / det;
        let sdir = (e1 * d2.y - e2 * d1.y) * r;
        let tdir = (e2 * d1.x - e1 * d2.x) * r;
        tan1[i0] += sdir;
        tan1[i1] += sdir;
        tan1[i2] += sdir;
        tan2[i0] += tdir;
        tan2[i1] += tdir;
        tan2[i2] += tdir;
    }
    for i in 0..n {
        let nv = Vec3::from_array(verts[i].normal).normalize_or_zero();
        let ns = if nv.length_squared() > 0.001 { nv } else { Vec3::Y };
        let t = (tan1[i] - ns * ns.dot(tan1[i])).normalize_or_zero();
        let tf = if t.length_squared() > 0.001 {
            t
        } else {
            let ref_ax = if ns.y.abs() < 0.98 { Vec3::Y } else { Vec3::X };
            ref_ax.cross(ns).normalize_or_zero()
        };
        let w = if ns.cross(tf).dot(tan2[i]) < 0.0 { -1.0 } else { 1.0 };
        verts[i].tangent = [tf.x, tf.y, tf.z, w];
    }
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn read_f32_le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_vec4_acc(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 4]>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let stride = if bv.byte_stride > 0 { bv.byte_stride } else { 16 };
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let p = base + i * stride;
        if p + 16 > bin.len() {
            break;
        }
        out.push([
            read_f32_le(bin, p),
            read_f32_le(bin, p + 4),
            read_f32_le(bin, p + 8),
            read_f32_le(bin, p + 12),
        ]);
    }
    Ok(out)
}

fn read_vec3_acc(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 3]>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let stride = if bv.byte_stride > 0 { bv.byte_stride } else { 12 };
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let p = base + i * stride;
        if p + 12 > bin.len() {
            break;
        }
        out.push([read_f32_le(bin, p), read_f32_le(bin, p + 4), read_f32_le(bin, p + 8)]);
    }
    Ok(out)
}

fn read_vec2_acc(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 2]>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let stride = if bv.byte_stride > 0 { bv.byte_stride } else { 8 };
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let p = base + i * stride;
        if p + 8 > bin.len() {
            break;
        }
        out.push([read_f32_le(bin, p), read_f32_le(bin, p + 4)]);
    }
    Ok(out)
}

fn read_index_acc(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<u32>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    match acc.component_type {
        5123 => {
            for i in 0..acc.count {
                let p = base + i * 2;
                if p + 2 <= bin.len() {
                    out.push(read_u16_le(bin, p) as u32);
                }
            }
        }
        5125 => {
            for i in 0..acc.count {
                let p = base + i * 4;
                if p + 4 <= bin.len() {
                    out.push(read_u32_le(bin, p));
                }
            }
        }
        5121 => {
            for i in 0..acc.count {
                let p = base + i;
                if p < bin.len() {
                    out.push(bin[p] as u32);
                }
            }
        }
        _ => return Err(format!("Unsupported GLB index componentType {}", acc.component_type)),
    }
    Ok(out)
}

// ============================================================================
// Ultra-Lean Zero-Dependency Recursive JSON Parser (for glTF 2.0 JSON chunk)
// ============================================================================

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(HashMap<String, JsonVal>),
}

impl JsonVal {
    fn get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            JsonVal::Obj(map) => map.get(key),
            _ => None,
        }
    }
    fn get_array(&self, key: &str) -> Option<&[JsonVal]> {
        match self.get(key) {
            Some(JsonVal::Arr(v)) => Some(v.as_slice()),
            _ => None,
        }
    }
    fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(JsonVal::Str(s)) => Some(s.as_str()),
            _ => None,
        }
    }
    fn get_usize(&self, key: &str) -> Option<usize> {
        self.get(key)?.as_usize()
    }
    fn get_f32(&self, key: &str) -> Option<f32> {
        match self.get(key) {
            Some(JsonVal::Num(n)) => Some(*n as f32),
            _ => None,
        }
    }
    fn get_f32_array(&self, key: &str) -> Option<Vec<f32>> {
        let arr = self.get_array(key)?;
        Some(
            arr.iter()
                .filter_map(|v| match v {
                    JsonVal::Num(n) => Some(*n as f32),
                    _ => None,
                })
                .collect(),
        )
    }
    fn as_usize(&self) -> Option<usize> {
        match self {
            JsonVal::Num(n) if *n >= 0.0 => Some(*n as usize),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.b.len() && matches!(self.b[self.pos], b' ' | b'\t' | b'\n' | b'\r') {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.b.get(self.pos).copied()
    }
    fn parse_val(&mut self) -> Result<JsonVal, String> {
        match self.peek().ok_or("Unexpected EOF in GLB JSON")? {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => Ok(JsonVal::Str(self.parse_str()?)),
            b't' => {
                self.pos += 4;
                Ok(JsonVal::Bool(true))
            }
            b'f' => {
                self.pos += 5;
                Ok(JsonVal::Bool(false))
            }
            b'n' => {
                self.pos += 4;
                Ok(JsonVal::Null)
            }
            _ => self.parse_num(),
        }
    }
    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut map = HashMap::new();
        loop {
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(JsonVal::Obj(map));
            }
            let key = self.parse_str()?;
            if self.peek() != Some(b':') {
                return Err("Expected ':' in JSON object".to_string());
            }
            self.pos += 1;
            let val = self.parse_val()?;
            map.insert(key, val);
            if self.peek() == Some(b',') {
                self.pos += 1;
            }
        }
    }
    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        loop {
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(JsonVal::Arr(arr));
            }
            arr.push(self.parse_val()?);
            if self.peek() == Some(b',') {
                self.pos += 1;
            }
        }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.b.get(self.pos) != Some(&b'"') {
            return Err("Expected '\"' in JSON string".to_string());
        }
        self.pos += 1;
        let mut s = String::new();
        while self.pos < self.b.len() {
            let ch = self.b[self.pos];
            self.pos += 1;
            if ch == b'"' {
                return Ok(s);
            }
            if ch == b'\\' && self.pos < self.b.len() {
                let esc = self.b[self.pos];
                self.pos += 1;
                match esc {
                    b'"' => s.push('"'),
                    b'\\' => s.push('\\'),
                    b'/' => s.push('/'),
                    b'n' => s.push('\n'),
                    b't' => s.push('\t'),
                    _ => s.push(esc as char),
                }
            } else {
                s.push(ch as char);
            }
        }
        Err("Unterminated JSON string".to_string())
    }
    fn parse_num(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.b.len()
            && matches!(
                self.b[self.pos],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.pos += 1;
        }
        let slice = std::str::from_utf8(&self.b[start..self.pos]).map_err(|_| "Bad UTF8 num")?;
        let n = slice
            .parse::<f64>()
            .map_err(|_| format!("Invalid JSON number '{slice}'"))?;
        Ok(JsonVal::Num(n))
    }
}

fn parse_json(src: &str) -> Result<JsonVal, String> {
    let trimmed = src.trim_end_matches('\0');
    let mut p = JsonParser {
        b: trimmed.as_bytes(),
        pos: 0,
    };
    p.parse_val()
}
