//! Zero-Bloat Binary glTF 2.0 (`.glb`) Mesh Loader for Spielcade Engine v2.0
//!
//! Decodes standard `.glb` assets exported from Blender / `gltfpack` directly into
//! `MeshData` (`PbrVertex` with MikkTSpace tangents + dual UV/AO + `u32` indices).

use glam::Vec3;

use crate::mesh::{MeshData, PbrVertex};

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

#[derive(Clone, Copy)]
struct BufferView {
    byte_offset: usize,
    byte_length: usize,
    byte_stride: usize,
}

#[derive(Clone, Copy)]
struct Accessor {
    buffer_view: usize,
    byte_offset: usize,
    component_type: u32,
    count: usize,
}

/// Parses the first triangle mesh primitive from a binary `.glb` buffer into `MeshData`.
/// Preserves exported `TANGENT` attributes when present, or auto-computes orthogonal tangents.
pub fn load_glb_first_mesh(bytes: &[u8]) -> Result<MeshData, String> {
    if bytes.len() < 20 {
        return Err("GLB buffer too short".to_string());
    }
    let magic = read_u32_le(bytes, 0);
    let version = read_u32_le(bytes, 4);
    if magic != GLB_MAGIC || version != 2 {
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
            CHUNK_JSON => {
                json_str = std::str::from_utf8(&bytes[start..end]).ok();
            }
            CHUNK_BIN => {
                bin_slice = Some(&bytes[start..end]);
            }
            _ => {}
        }
        offset = end;
    }

    let json = json_str.ok_or_else(|| "GLB missing JSON chunk".to_string())?;
    let bin = bin_slice.ok_or_else(|| "GLB missing BIN chunk".to_string())?;

    let views = parse_buffer_views(json);
    let accessors = parse_accessors(json);

    let pos_acc = extract_named_int(json, "\"POSITION\"")
        .ok_or_else(|| "GLB missing POSITION attribute".to_string())?;
    let norm_acc = extract_named_int(json, "\"NORMAL\"");
    let tan_acc = extract_named_int(json, "\"TANGENT\"");
    let uv_acc = extract_named_int(json, "\"TEXCOORD_0\"");
    let uv1_acc = extract_named_int(json, "\"TEXCOORD_1\"");
    let idx_acc = extract_named_int(json, "\"indices\"");

    let positions =
        read_vec3_accessor(bin, &views, *accessors.get(pos_acc).ok_or("Bad POSITION accessor")?)?;
    let normals = match norm_acc.and_then(|i| accessors.get(i)) {
        Some(acc) => read_vec3_accessor(bin, &views, *acc).unwrap_or_default(),
        None => Vec::new(),
    };
    let tangents = match tan_acc.and_then(|i| accessors.get(i)) {
        Some(acc) => read_vec4_accessor(bin, &views, *acc).unwrap_or_default(),
        None => Vec::new(),
    };
    let uvs = match uv_acc.and_then(|i| accessors.get(i)) {
        Some(acc) => read_vec2_accessor(bin, &views, *acc).unwrap_or_default(),
        None => Vec::new(),
    };
    let uv1s = match uv1_acc.and_then(|i| accessors.get(i)) {
        Some(acc) => read_vec2_accessor(bin, &views, *acc).unwrap_or_default(),
        None => Vec::new(),
    };

    let indices = match idx_acc.and_then(|i| accessors.get(i)) {
        Some(acc) => read_index_accessor(bin, &views, *acc)?,
        None => (0..positions.len() as u32).collect(),
    };

    let final_normals = if normals.len() == positions.len() {
        normals
    } else {
        compute_smooth_normals(&positions, &indices)
    };

    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in &positions {
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let y_span = (max_y - min_y).max(0.01);

    let has_authored_tangents = tangents.len() == positions.len();
    let mut vertices = Vec::with_capacity(positions.len());
    for i in 0..positions.len() {
        let p = positions[i];
        let n = final_normals[i];
        let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
        let height_norm = ((p[1] - min_y) / y_span).clamp(0.0, 1.0);
        let baked_ao = 0.52 + 0.48 * height_norm;
        let uv1_ao = uv1s.get(i).copied().unwrap_or([baked_ao, 0.0]);
        let tangent = if has_authored_tangents {
            tangents[i]
        } else {
            [1.0, 0.0, 0.0, 1.0]
        };
        vertices.push(PbrVertex {
            position: p,
            normal: n,
            tangent,
            uv,
            uv1_ao,
        });
    }

    let mut mesh = MeshData { vertices, indices };
    if !has_authored_tangents {
        mesh.compute_tangents();
    }
    Ok(mesh)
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
        let fn_vec = (pb - pa).cross(pc - pa);
        accum[a] += fn_vec;
        accum[b] += fn_vec;
        accum[c] += fn_vec;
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

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_f32_le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_vec4_accessor(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 4]>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let stride = if bv.byte_stride > 0 { bv.byte_stride } else { 16 };
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let p = base + i * stride;
        if p + 16 > bin.len() || p + 16 > bv.byte_offset + bv.byte_length {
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

fn read_vec3_accessor(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 3]>, String> {
    let bv = views.get(acc.buffer_view).ok_or("Missing bufferView")?;
    let stride = if bv.byte_stride > 0 { bv.byte_stride } else { 12 };
    let base = bv.byte_offset + acc.byte_offset;
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let p = base + i * stride;
        if p + 12 > bin.len() || p + 12 > bv.byte_offset + bv.byte_length {
            break;
        }
        out.push([read_f32_le(bin, p), read_f32_le(bin, p + 4), read_f32_le(bin, p + 8)]);
    }
    Ok(out)
}

fn read_vec2_accessor(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<[f32; 2]>, String> {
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

fn read_index_accessor(bin: &[u8], views: &[BufferView], acc: Accessor) -> Result<Vec<u32>, String> {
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

fn extract_array_slice<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let pos = json.find(key)?;
    let rest = &json[pos + key.len()..];
    let open = rest.find('[')?;
    let bytes = rest.as_bytes();
    let mut depth = 0i32;
    for (i, &ch) in bytes[open..].iter().enumerate() {
        if ch == b'[' {
            depth += 1;
        } else if ch == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(&rest[open + 1..open + i]);
            }
        }
    }
    None
}

fn split_objects(array_body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = array_body.as_bytes();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, &ch) in bytes.iter().enumerate() {
        if ch == b'{' {
            if depth == 0 {
                start = i;
            }
            depth += 1;
        } else if ch == b'}' {
            depth -= 1;
            if depth == 0 {
                out.push(&array_body[start..=i]);
            }
        }
    }
    out
}

fn extract_named_int(obj: &str, key: &str) -> Option<usize> {
    let pos = obj.find(key)?;
    let after_key = &obj[pos + key.len()..];
    let colon = after_key.find(':')?;
    let val = after_key[colon + 1..].trim_start();
    let end = val.find(|c: char| !c.is_ascii_digit()).unwrap_or(val.len());
    if end == 0 {
        return None;
    }
    val[..end].parse::<usize>().ok()
}

fn parse_buffer_views(json: &str) -> Vec<BufferView> {
    let Some(slice) = extract_array_slice(json, "\"bufferViews\"") else {
        return Vec::new();
    };
    split_objects(slice)
        .into_iter()
        .map(|obj| BufferView {
            byte_offset: extract_named_int(obj, "\"byteOffset\"").unwrap_or(0),
            byte_length: extract_named_int(obj, "\"byteLength\"").unwrap_or(0),
            byte_stride: extract_named_int(obj, "\"byteStride\"").unwrap_or(0),
        })
        .collect()
}

fn parse_accessors(json: &str) -> Vec<Accessor> {
    let Some(slice) = extract_array_slice(json, "\"accessors\"") else {
        return Vec::new();
    };
    split_objects(slice)
        .into_iter()
        .map(|obj| Accessor {
            buffer_view: extract_named_int(obj, "\"bufferView\"").unwrap_or(0),
            byte_offset: extract_named_int(obj, "\"byteOffset\"").unwrap_or(0),
            component_type: extract_named_int(obj, "\"componentType\"").unwrap_or(5126) as u32,
            count: extract_named_int(obj, "\"count\"").unwrap_or(0),
        })
        .collect()
}
