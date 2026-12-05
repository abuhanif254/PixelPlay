#!/usr/bin/env node
/**
 * Spielcade Engine v2.0 — Binary glTF 2.0 (`.glb`) Asset Pack Baker (`tools/bake-glb-pack.mjs`)
 *
 * Generates real, Blender-compatible binary glTF 2.0 (`.glb`) multi-node scenes with:
 *   - Strict glTF 2.0 binary layout (`glTF` v2 header + padded `JSON` & `BIN\0` chunks)
 *   - Interleaved/aligned `POSITION`, `NORMAL`, `TEXCOORD_0`, `indices` (u16/u32)
 *   - PBR metallic-roughness materials (`baseColorFactor`, `metallicFactor`, `roughnessFactor`, `emissiveFactor`)
 *   - Hierarchical named nodes & automatic `_COL` physics collider meshes
 *
 * Outputs:
 *   - Raw master `.glb` files -> `assets-raw/<slug>/models/` (swap with custom Blender `.glb` anytime!)
 *   - Staged CDN assets + `scene-manifest.json` -> `dist/r2/games/<slug>/v<version>/assets/`
 *     and `apps/web/public/wasm-local/<slug>/v<version>/assets/`
 *
 * Usage:
 *   node tools/bake-glb-pack.mjs --slug cyber-canyon-drift --version 0.6.0
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, '..');

function parseArgs(argv) {
  const args = {
    slug: 'cyber-canyon-drift',
    version: '0.6.0',
    budgetMb: 6.0,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--slug') args.slug = argv[++i];
    else if (a === '--version') args.version = argv[++i];
    else if (a === '--budget-mb') args.budgetMb = Number(argv[++i]);
  }
  return args;
}

// ============================================================================
// Pure-JS 3D Vector / Quaternion / Mesh Builder (Right-Handed Y-Up, CCW Faces)
// ============================================================================

function v3(x, y, z) {
  return [x, y, z];
}
function vSub(a, b) {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}
function vAdd(a, b) {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}
function vScale(a, s) {
  return [a[0] * s, a[1] * s, a[2] * s];
}
function vCross(a, b) {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}
function vLen(a) {
  return Math.hypot(a[0], a[1], a[2]);
}
function vNorm(a) {
  const l = vLen(a);
  return l > 1e-6 ? [a[0] / l, a[1] / l, a[2] / l] : [0, 1, 0];
}

function rotX(p, rad) {
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c];
}
function rotY(p, rad) {
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c];
}
function rotZ(p, rad) {
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]];
}

class MeshBuilder {
  constructor() {
    this.positions = [];
    this.normals = [];
    this.uvs = [];
    this.indices = [];
  }

  pushVertex(pos, norm, uv) {
    const idx = this.positions.length / 3;
    this.positions.push(pos[0], pos[1], pos[2]);
    this.normals.push(norm[0], norm[1], norm[2]);
    this.uvs.push(uv[0], uv[1]);
    return idx;
  }

  pushQuad(p0, p1, p2, p3, n, uScale = 1, vScale = 1) {
    const base = this.positions.length / 3;
    this.pushVertex(p0, n, [0, 0]);
    this.pushVertex(p1, n, [uScale, 0]);
    this.pushVertex(p2, n, [uScale, vScale]);
    this.pushVertex(p3, n, [0, vScale]);
    this.indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }

  /**
   * Pushes an axis-aligned or Euler-rotated box (`rx, ry, rz`) centered at `center`
   * with half-extents `(hx, hy, hz)`. All 6 faces strictly outward CCW.
   */
  pushBox(center, half, rot = [0, 0, 0], uvTiling = 1) {
    const [hx, hy, hz] = half;
    const [rx, ry, rz] = rot;
    const xformP = (p) => {
      let q = p;
      if (rz) q = rotZ(q, rz);
      if (rx) q = rotX(q, rx);
      if (ry) q = rotY(q, ry);
      return vAdd(q, center);
    };
    const xformN = (n) => {
      let q = n;
      if (rz) q = rotZ(q, rz);
      if (rx) q = rotX(q, rx);
      if (ry) q = rotY(q, ry);
      return vNorm(q);
    };

    const faces = [
      // +Z
      {
        pts: [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]],
        n: [0, 0, 1],
        u: hx * 2 * uvTiling,
        v: hy * 2 * uvTiling,
      },
      // -Z
      {
        pts: [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]],
        n: [0, 0, -1],
        u: hx * 2 * uvTiling,
        v: hy * 2 * uvTiling,
      },
      // +X
      {
        pts: [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]],
        n: [1, 0, 0],
        u: hz * 2 * uvTiling,
        v: hy * 2 * uvTiling,
      },
      // -X
      {
        pts: [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]],
        n: [-1, 0, 0],
        u: hz * 2 * uvTiling,
        v: hy * 2 * uvTiling,
      },
      // +Y
      {
        pts: [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]],
        n: [0, 1, 0],
        u: hx * 2 * uvTiling,
        v: hz * 2 * uvTiling,
      },
      // -Y
      {
        pts: [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]],
        n: [0, -1, 0],
        u: hx * 2 * uvTiling,
        v: hz * 2 * uvTiling,
      },
    ];

    for (const f of faces) {
      this.pushQuad(
        xformP(f.pts[0]),
        xformP(f.pts[1]),
        xformP(f.pts[2]),
        xformP(f.pts[3]),
        xformN(f.n),
        f.u,
        f.v
      );
    }
  }

  /**
   * Pushes a tapered 8-corner prism/beam connecting two 3D points `p0` -> `p1`
   * with rectangular cross-section `(halfW, halfT)` — ideal for bridge cables & trusses!
   */
  pushBeam(p0, p1, halfW, halfT, uvTiling = 0.5) {
    const dir = vSub(p1, p0);
    const len = vLen(dir);
    if (len < 1e-4) return;
    const zAxis = vScale(dir, 1 / len);
    const refUp = Math.abs(zAxis[1]) < 0.94 ? [0, 1, 0] : [1, 0, 0];
    const xAxis = vNorm(vCross(refUp, zAxis));
    const yAxis = vNorm(vCross(zAxis, xAxis));

    const toWorld = (lx, ly, lz) => [
      p0[0] + xAxis[0] * lx + yAxis[0] * ly + zAxis[0] * lz,
      p0[1] + xAxis[1] * lx + yAxis[1] * ly + zAxis[1] * lz,
      p0[2] + xAxis[2] * lx + yAxis[2] * ly + zAxis[2] * lz,
    ];

    // 4 side walls around beam axis (strictly outward CCW)
    const c00 = toWorld(-halfW, -halfT, 0);
    const c10 = toWorld(halfW, -halfT, 0);
    const c11 = toWorld(halfW, halfT, 0);
    const c01 = toWorld(-halfW, halfT, 0);

    const d00 = toWorld(-halfW, -halfT, len);
    const d10 = toWorld(halfW, -halfT, len);
    const d11 = toWorld(halfW, halfT, len);
    const d01 = toWorld(-halfW, halfT, len);

    const uLen = len * uvTiling;
    this.pushQuad(c01, c11, d11, d01, yAxis, halfW * 2 * uvTiling, uLen);
    this.pushQuad(c10, c00, d00, d10, vScale(yAxis, -1), halfW * 2 * uvTiling, uLen);
    this.pushQuad(c11, c10, d10, d11, xAxis, halfT * 2 * uvTiling, uLen);
    this.pushQuad(c00, c01, d01, d00, vScale(xAxis, -1), halfT * 2 * uvTiling, uLen);
    // Caps
    this.pushQuad(c10, c11, c01, c00, vScale(zAxis, -1), 1, 1);
    this.pushQuad(d00, d01, d11, d10, zAxis, 1, 1);
  }

  /**
   * Pushes a cylinder centered at `center`, oriented along `'y'` or `'x'` axis.
   */
  pushCylinder(center, radiusTop, radiusBot, length, segs, axis = 'y') {
    const half = length * 0.5;
    const mapPt = (a, b, c) =>
      axis === 'x'
        ? [center[0] + c, center[1] + b, center[2] + a]
        : [center[0] + a, center[1] + c, center[2] + b];
    const mapN = (a, b, c) => (axis === 'x' ? vNorm([c, b, a]) : vNorm([a, c, b]));

    const slope = (radiusBot - radiusTop) / Math.max(length, 1e-4);

    // Side ring
    for (let i = 0; i < segs; i++) {
      const a0 = (i / segs) * Math.PI * 2;
      const a1 = ((i + 1) / segs) * Math.PI * 2;
      const c0 = Math.cos(a0);
      const s0 = Math.sin(a0);
      const c1 = Math.cos(a1);
      const s1 = Math.sin(a1);

      const p0 = mapPt(c0 * radiusBot, s0 * radiusBot, -half);
      const p1 = mapPt(c1 * radiusBot, s1 * radiusBot, -half);
      const p2 = mapPt(c1 * radiusTop, s1 * radiusTop, half);
      const p3 = mapPt(c0 * radiusTop, s0 * radiusTop, half);

      const n0 = mapN(c0, s0, slope);
      const n1 = mapN(c1, s1, slope);

      const base = this.positions.length / 3;
      this.pushVertex(p0, n0, [i / segs, 0]);
      this.pushVertex(p1, n1, [(i + 1) / segs, 0]);
      this.pushVertex(p2, n1, [(i + 1) / segs, 1]);
      this.pushVertex(p3, n0, [i / segs, 1]);

      if (axis === 'y') {
        // Outward normal for Y-cylinder: (cos, 0, sin) -> need (p0, p3, p2), (p0, p2, p1)
        this.indices.push(base, base + 3, base + 2, base, base + 2, base + 1);
      } else {
        // Outward normal for X-cylinder: (0, sin, cos) -> (p0, p1, p2), (p0, p2, p3)
        this.indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
      }
    }

    // End caps
    for (const end of [-1, 1]) {
      const r = end > 0 ? radiusTop : radiusBot;
      const n = mapN(0, 0, end);
      const centerIdx = this.pushVertex(mapPt(0, 0, end * half), n, [0.5, 0.5]);
      const ringStart = this.positions.length / 3;
      for (let i = 0; i <= segs; i++) {
        const a = (i / segs) * Math.PI * 2;
        const c = Math.cos(a);
        const s = Math.sin(a);
        this.pushVertex(mapPt(c * r, s * r, end * half), n, [0.5 + c * 0.5, 0.5 + s * 0.5]);
      }
      for (let i = 0; i < segs; i++) {
        const flip = axis === 'y' ? end > 0 : end < 0;
        if (flip) {
          this.indices.push(centerIdx, ringStart + i + 1, ringStart + i);
        } else {
          this.indices.push(centerIdx, ringStart + i, ringStart + i + 1);
        }
      }
    }
  }
}

// ============================================================================
// Binary glTF 2.0 (`.glb`) Encoder
// ============================================================================

function encodeGlb({ materials, meshes, nodes }) {
  const binParts = [];
  let binOffset = 0;
  const bufferViews = [];
  const accessors = [];

  const appendTyped = (typedArray, target) => {
    // Pad to 4-byte boundary per glTF 2.0 spec
    const pad = (4 - (binOffset % 4)) % 4;
    if (pad > 0) {
      binParts.push(Buffer.alloc(pad));
      binOffset += pad;
    }
    const buf = Buffer.from(typedArray.buffer, typedArray.byteOffset, typedArray.byteLength);
    const bvIdx = bufferViews.length;
    const bv = {
      buffer: 0,
      byteOffset: binOffset,
      byteLength: buf.length,
    };
    if (target) bv.target = target;
    bufferViews.push(bv);
    binParts.push(buf);
    binOffset += buf.length;
    return bvIdx;
  };

  const gltfMeshes = meshes.map((m) => {
    const b = m.builder;
    const vertCount = b.positions.length / 3;
    const posArr = new Float32Array(b.positions);
    const normArr = new Float32Array(b.normals);
    const uvArr = new Float32Array(b.uvs);

    // Compute strict glTF 2.0 min/max for POSITION accessor
    const pMin = [Infinity, Infinity, Infinity];
    const pMax = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < posArr.length; i += 3) {
      for (let k = 0; k < 3; k++) {
        const val = posArr[i + k];
        if (val < pMin[k]) pMin[k] = val;
        if (val > pMax[k]) pMax[k] = val;
      }
    }

    const useU16 = vertCount < 65535;
    const idxArr = useU16 ? new Uint16Array(b.indices) : new Uint32Array(b.indices);

    const posBv = appendTyped(posArr, 34962);
    const normBv = appendTyped(normArr, 34962);
    const uvBv = appendTyped(uvArr, 34962);
    const idxBv = appendTyped(idxArr, 34963);

    const posAcc = accessors.length;
    accessors.push({
      bufferView: posBv,
      componentType: 5126,
      count: vertCount,
      type: 'VEC3',
      min: pMin,
      max: pMax,
    });
    const normAcc = accessors.length;
    accessors.push({
      bufferView: normBv,
      componentType: 5126,
      count: vertCount,
      type: 'VEC3',
    });
    const uvAcc = accessors.length;
    accessors.push({
      bufferView: uvBv,
      componentType: 5126,
      count: vertCount,
      type: 'VEC2',
    });
    const idxAcc = accessors.length;
    accessors.push({
      bufferView: idxBv,
      componentType: useU16 ? 5123 : 5125,
      count: idxArr.length,
      type: 'SCALAR',
    });

    const prim = {
      attributes: {
        POSITION: posAcc,
        NORMAL: normAcc,
        TEXCOORD_0: uvAcc,
      },
      indices: idxAcc,
    };
    if (typeof m.material === 'number') {
      prim.material = m.material;
    }

    return {
      name: m.name,
      primitives: [prim],
    };
  });

  // Pad BIN chunk to 4-byte boundary with 0x00
  const binPad = (4 - (binOffset % 4)) % 4;
  if (binPad > 0) {
    binParts.push(Buffer.alloc(binPad));
    binOffset += binPad;
  }
  const binBuffer = Buffer.concat(binParts);

  const rootNodeIndices = nodes
    .map((n, idx) => ({ n, idx }))
    .filter(({ idx }) => !nodes.some((other) => other.children && other.children.includes(idx)))
    .map(({ idx }) => idx);

  const gltfJson = {
    asset: {
      version: '2.0',
      generator: 'Spielcade Engine v2.0 GLB Asset Baker',
    },
    scene: 0,
    scenes: [{ name: 'SpielcadeScene', nodes: rootNodeIndices }],
    nodes,
    materials,
    meshes: gltfMeshes,
    accessors,
    bufferViews,
    buffers: [{ byteLength: binBuffer.length }],
  };

  let jsonBytes = Buffer.from(JSON.stringify(gltfJson), 'utf8');
  const jsonPad = (4 - (jsonBytes.length % 4)) % 4;
  if (jsonPad > 0) {
    jsonBytes = Buffer.concat([jsonBytes, Buffer.from(' '.repeat(jsonPad), 'utf8')]);
  }

  const totalLength = 12 + 8 + jsonBytes.length + 8 + binBuffer.length;
  const header = Buffer.alloc(12);
  header.writeUInt32LE(0x46546c67, 0); // "glTF"
  header.writeUInt32LE(2, 4); // version 2
  header.writeUInt32LE(totalLength, 8);

  const jsonChunkHdr = Buffer.alloc(8);
  jsonChunkHdr.writeUInt32LE(jsonBytes.length, 0);
  jsonChunkHdr.writeUInt32LE(0x4e4f534a, 4); // "JSON"

  const binChunkHdr = Buffer.alloc(8);
  binChunkHdr.writeUInt32LE(binBuffer.length, 0);
  binChunkHdr.writeUInt32LE(0x004e4942, 4); // "BIN\0"

  return Buffer.concat([header, jsonChunkHdr, jsonBytes, binChunkHdr, binBuffer]);
}

// ============================================================================
// Pack 1: VX-09 Obsidian Viper Mk.II Multi-Node Articulated Hypercar `.glb`
// ============================================================================

function buildVx09HypercarGlb() {
  // 1. Active GT Swan-Neck Airfoil Wing (centered around hinge pivot at local (0, 0, 0))
  const activeWing = new MeshBuilder();
  // Main cambered multi-segment aerodynamic airfoil blade
  activeWing.pushBox([0.0, 0.02, -0.02], [0.72, 0.032, 0.16], [-0.07, 0, 0], 1.5);
  // Secondary upper Gurney aero flap
  activeWing.pushBox([0.0, 0.055, -0.14], [0.68, 0.018, 0.07], [-0.20, 0, 0], 1.5);
  // Swept wingtip extensions
  activeWing.pushBox([-0.92, -0.01, 0.0], [0.24, 0.028, 0.15], [-0.07, 0.08, -0.11], 1.5);
  activeWing.pushBox([0.92, -0.01, 0.0], [0.24, 0.028, 0.15], [-0.07, -0.08, 0.11], 1.5);
  // Sculpted motorsport vertical endplates with lower aerodynamic cutout
  activeWing.pushBox([-1.15, -0.07, -0.02], [0.022, 0.19, 0.25], [0, 0, 0], 1.2);
  activeWing.pushBox([1.15, -0.07, -0.02], [0.022, 0.19, 0.25], [0, 0, 0], 1.2);
  // Twin hydraulic DRS actuator brackets on underside
  activeWing.pushBox([-0.46, -0.05, 0.03], [0.03, 0.06, 0.08], [0, 0, 0], 1.0);
  activeWing.pushBox([0.46, -0.05, 0.03], [0.03, 0.06, 0.08], [0, 0, 0], 1.0);

  // 2. Ventilated Carbon-Ceramic Brake Rotor Disc (glows orange-red under heavy braking!)
  const brakeDisc = new MeshBuilder();
  brakeDisc.pushCylinder([0, 0, 0], 0.215, 0.215, 0.068, 24, 'x');
  // Central rotor mounting bell
  brakeDisc.pushCylinder([0, 0, 0], 0.105, 0.105, 0.095, 16, 'x');

  // 3. Sculpted 10-Spoke Twin-Y Motorsport Forged Alloy Rim (upgrades wheel detail on stream!)
  const rim = new MeshBuilder();
  // Deep concave barrel lip
  rim.pushCylinder([0, 0, 0], 0.288, 0.288, 0.355, 24, 'x');
  // Central anodized center-lock nut hub
  rim.pushCylinder([0, 0, 0], 0.082, 0.075, 0.39, 12, 'x');
  // 5 Twin-Y spokes (10 sculpted spokes total!)
  for (let i = 0; i < 5; i++) {
    const baseAng = (i / 5) * Math.PI * 2;
    for (const sgn of [-1, 1]) {
      const a0 = baseAng + sgn * 0.08;
      const a1 = baseAng + sgn * 0.25;
      const pInner = [0, Math.sin(a0) * 0.075, Math.cos(a0) * 0.075];
      const pOuter = [0, Math.sin(a1) * 0.275, Math.cos(a1) * 0.275];
      // Outer & inner face spokes
      rim.pushBeam(
        [0.145, pInner[1], pInner[2]],
        [0.165, pOuter[1], pOuter[2]],
        0.014,
        0.016,
        1.0
      );
      rim.pushBeam(
        [-0.145, pInner[1], pInner[2]],
        [-0.165, pOuter[1], pOuter[2]],
        0.014,
        0.016,
        1.0
      );
    }
  }

  // 4. Embedded `_COL` Physics Collision Hull (automatically extracted by `spielcade-scene`)
  const chassisCol = new MeshBuilder();
  chassisCol.pushBox([0.0, 0.56, 0.0], [1.02, 0.36, 2.34], [0, 0, 0], 1.0);
  chassisCol.pushBox([0.0, 0.98, -0.15], [0.68, 0.20, 1.15], [0, 0, 0], 1.0);

  return encodeGlb({
    materials: [
      {
        name: 'car_carbon',
        pbrMetallicRoughness: {
          baseColorFactor: [0.16, 0.18, 0.22, 1.0],
          metallicFactor: 0.42,
          roughnessFactor: 0.30,
        },
      },
      {
        name: 'brake_ceramic',
        pbrMetallicRoughness: {
          baseColorFactor: [0.36, 0.32, 0.30, 1.0],
          metallicFactor: 0.78,
          roughnessFactor: 0.36,
        },
        emissiveFactor: [0.0, 0.0, 0.0],
      },
      {
        name: 'forged_alloy',
        pbrMetallicRoughness: {
          baseColorFactor: [0.74, 0.78, 0.86, 1.0],
          metallicFactor: 0.95,
          roughnessFactor: 0.14,
        },
      },
    ],
    meshes: [
      { name: 'Active_Wing', builder: activeWing, material: 0 },
      { name: 'Brake_Disc', builder: brakeDisc, material: 1 },
      { name: 'Rim', builder: rim, material: 2 },
      { name: 'Chassis_COL', builder: chassisCol },
    ],
    nodes: [
      { name: 'VX09_Hypercar', children: [1, 2, 3, 4] },
      { name: 'Active_Wing', mesh: 0, translation: [0.0, 1.18, -2.08] },
      { name: 'Brake_Disc', mesh: 1, translation: [0.0, 0.0, 0.0] },
      { name: 'Rim', mesh: 2, translation: [0.0, 0.0, 0.0] },
      { name: 'Chassis_COL', mesh: 3, translation: [0.0, 0.0, 0.0] },
    ],
  });
}

// ============================================================================
// Pack 2: Modular Instanced 3D Canyon World Props `.glb`
// ============================================================================

function buildCanyonPropsGlb() {
  // 1. Hairpin Reflective Chevron Sign (faces -Z oncoming traffic; instanced 72x in 1 draw call!)
  const chevron = new MeshBuilder();
  // Galvanized twin steel mounting posts
  chevron.pushBox([-0.44, 0.78, 0.06], [0.055, 0.78, 0.055], [0, 0, 0], 1.0);
  chevron.pushBox([0.44, 0.78, 0.06], [0.055, 0.78, 0.055], [0, 0, 0], 1.0);
  // Main aluminum warning signboard backing
  chevron.pushBox([0.0, 1.48, 0.0], [0.72, 0.56, 0.045], [0, 0, 0], 1.0);
  // Embossed 3D Chevron Arrow bars protruding slightly toward oncoming headlights (-Z face)
  chevron.pushBeam([-0.30, 1.82, -0.055], [0.22, 1.48, -0.055], 0.09, 0.032, 1.0);
  chevron.pushBeam([-0.30, 1.14, -0.055], [0.22, 1.48, -0.055], 0.09, 0.032, 1.0);

  // 2. Brutalist Ribbed Concrete Canyon Tunnel Vault Arch (spans 25.8m across road + 11.4m tall!)
  // Local +X = track left, -X = track right, +Y = up, +Z = forward along tunnel
  const tunnelArch = new MeshBuilder();
  const halfSpan = 12.6; // clears ROAD_HALF_WIDTH (11.5) + guardrails cleanly!
  // Left & Right heavy concrete portal buttress walls
  tunnelArch.pushBox([-halfSpan, 4.4, 0.0], [1.1, 4.8, 2.55], [0, 0, 0], 0.25);
  tunnelArch.pushBox([halfSpan, 4.4, 0.0], [1.1, 4.8, 2.55], [0, 0, 0], 0.25);
  // Angled upper haunch chamfers connecting walls to vault roof
  tunnelArch.pushBeam([-halfSpan + 0.2, 8.2, 0.0], [-7.4, 11.1, 0.0], 2.50, 0.88, 0.25);
  tunnelArch.pushBeam([halfSpan - 0.2, 8.2, 0.0], [7.4, 11.1, 0.0], 2.50, 0.88, 0.25);
  // Massive ribbed overhead ceiling deck slab
  tunnelArch.pushBox([0.0, 11.4, 0.0], [8.2, 0.92, 2.55], [0, 0, 0], 0.25);
  // Deep architectural structural concrete shadow rib ring protruding inward for rhythmic drama
  tunnelArch.pushBox([-halfSpan + 1.05, 4.4, 0.0], [0.36, 4.4, 0.48], [0, 0, 0], 0.4);
  tunnelArch.pushBox([halfSpan - 1.05, 4.4, 0.0], [0.36, 4.4, 0.48], [0, 0, 0], 0.4);
  tunnelArch.pushBox([0.0, 10.35, 0.0], [7.8, 0.42, 0.48], [0, 0, 0], 0.4);

  // 3. Towering 44m Cable-Stayed Suspension Bridge A-Frame Pylon + Stay Cables!
  const bridgePylon = new MeshBuilder();
  const pierX = 13.4; // outside road + guardrails
  // Twin deep foundation piers plunging down into the misty canyon gorge
  bridgePylon.pushBox([-pierX, -14.0, 0.0], [1.45, 16.0, 1.85], [0, 0, 0], 0.15);
  bridgePylon.pushBox([pierX, -14.0, 0.0], [1.45, 16.0, 1.85], [0, 0, 0], 0.15);
  // Twin soaring inward-leaning A-frame concrete/steel towers (0m -> 40m high!)
  bridgePylon.pushBeam([-pierX, 0.0, 0.0], [-5.2, 40.0, 0.0], 1.15, 1.35, 0.15);
  bridgePylon.pushBeam([pierX, 0.0, 0.0], [5.2, 40.0, 0.0], 1.15, 1.35, 0.15);
  // Upper portal cross-braces + crown beam (clears road at y=16.5m and y=35.5m!)
  bridgePylon.pushBox([0.0, 17.5, 0.0], [10.6, 0.95, 1.10], [0, 0, 0], 0.2);
  bridgePylon.pushBox([0.0, 36.5, 0.0], [6.6, 1.25, 1.25], [0, 0, 0], 0.2);
  // Under-deck suspension box girder spanning between piers
  bridgePylon.pushBox([0.0, -1.65, 0.0], [pierX + 0.5, 1.15, 2.2], [0, 0, 0], 0.2);
  // 4 pairs of taut diagonal steel stay cables fanning forward & backward to the deck edges!
  const anchorZ = [9.5, 17.5, 25.5];
  const anchorY = [24.0, 31.0, 38.0];
  for (let i = 0; i < anchorZ.length; i++) {
    const az = anchorZ[i];
    const ay = anchorY[i];
    const topX = pierX - ((pierX - 5.2) * ay) / 40.0;
    for (const sgn of [-1, 1]) {
      // Forward & rear stay cables on both sides
      bridgePylon.pushBeam([sgn * topX, ay, 0.0], [sgn * (pierX - 1.1), 0.9, az], 0.095, 0.095, 0.5);
      bridgePylon.pushBeam([sgn * topX, ay, 0.0], [sgn * (pierX - 1.1), 0.9, -az], 0.095, 0.095, 0.5);
    }
  }

  // 4. Weighted Knockable Motorsport Safety Bollard (instanced 24x with live Rapier3D physics!)
  const bollard = new MeshBuilder();
  // Heavy flared vulcanized base plate
  bollard.pushBox([0.0, -0.40, 0.0], [0.24, 0.055, 0.24], [0, 0, 0], 1.0);
  bollard.pushCylinder([0.0, -0.32, 0.0], 0.14, 0.18, 0.08, 12, 'y');
  // Ribbed high-visibility flexible post
  bollard.pushCylinder([0.0, 0.06, 0.0], 0.095, 0.115, 0.72, 14, 'y');
  // Molded reflector collar rings + top cap
  bollard.pushCylinder([0.0, 0.26, 0.0], 0.112, 0.112, 0.08, 14, 'y');
  bollard.pushCylinder([0.0, 0.08, 0.0], 0.114, 0.114, 0.08, 14, 'y');
  bollard.pushCylinder([0.0, 0.44, 0.0], 0.06, 0.095, 0.06, 14, 'y');

  // 5. Embedded `_COL` Tunnel Clearance Envelope Collider
  const tunnelCol = new MeshBuilder();
  tunnelCol.pushBox([-halfSpan, 4.4, 0.0], [1.1, 4.8, 2.55], [0, 0, 0], 1.0);
  tunnelCol.pushBox([halfSpan, 4.4, 0.0], [1.1, 4.8, 2.55], [0, 0, 0], 1.0);

  return encodeGlb({
    materials: [
      {
        name: 'chevron_reflective',
        pbrMetallicRoughness: {
          baseColorFactor: [0.98, 0.76, 0.08, 1.0],
          metallicFactor: 0.25,
          roughnessFactor: 0.28,
        },
        emissiveFactor: [0.95, 0.62, 0.05],
      },
      {
        name: 'concrete_gantry',
        pbrMetallicRoughness: {
          baseColorFactor: [0.42, 0.46, 0.54, 1.0],
          metallicFactor: 0.25,
          roughnessFactor: 0.72,
        },
      },
      {
        name: 'bollard_safety',
        pbrMetallicRoughness: {
          baseColorFactor: [1.0, 0.48, 0.08, 1.0],
          metallicFactor: 0.15,
          roughnessFactor: 0.34,
        },
      },
    ],
    meshes: [
      { name: 'Chevron_Sign', builder: chevron, material: 0 },
      { name: 'Tunnel_Arch', builder: tunnelArch, material: 1 },
      { name: 'Bridge_Pylon', builder: bridgePylon, material: 1 },
      { name: 'Bollard_Dynamic', builder: bollard, material: 2 },
      { name: 'Tunnel_Arch_COL', builder: tunnelCol },
    ],
    nodes: [
      { name: 'CanyonProps_Root', children: [1, 2, 3, 4, 5] },
      { name: 'Chevron_Sign', mesh: 0 },
      { name: 'Tunnel_Arch', mesh: 1 },
      { name: 'Bridge_Pylon', mesh: 2 },
      { name: 'Bollard_Dynamic', mesh: 3 },
      { name: 'Tunnel_Arch_COL', mesh: 4 },
    ],
  });
}

// ============================================================================
// Main CLI Entry
// ============================================================================

function main() {
  const args = parseArgs(process.argv.slice(2));
  const rawModelsDir = path.join(repoRoot, 'assets-raw', args.slug, 'models');
  const r2AssetsDir = path.join(repoRoot, 'dist', 'r2', 'games', args.slug, `v${args.version}`, 'assets');
  const localAssetsDir = path.join(
    repoRoot,
    'apps',
    'web',
    'public',
    'wasm-local',
    args.slug,
    `v${args.version}`,
    'assets'
  );

  for (const d of [rawModelsDir, r2AssetsDir, localAssetsDir]) {
    fs.mkdirSync(d, { recursive: true });
  }

  console.log(`[bake-glb] Baking binary glTF 2.0 (.glb) scene packs for ${args.slug} v${args.version}...`);

  const packs = [
    { name: 'vx09_hypercar', file: 'vx09_hypercar.glb', build: buildVx09HypercarGlb },
    { name: 'canyon_props', file: 'canyon_props.glb', build: buildCanyonPropsGlb },
  ];

  const manifestScenes = [];
  let glbTotalBytes = 0;

  for (const pack of packs) {
    const t0 = Date.now();
    const glb = pack.build();
    // Validate magic + version header before writing
    if (glb.readUInt32LE(0) !== 0x46546c67 || glb.readUInt32LE(4) !== 2) {
      throw new Error(`Invalid GLB v2 output for ${pack.name}`);
    }
    fs.writeFileSync(path.join(rawModelsDir, pack.file), glb);
    fs.writeFileSync(path.join(r2AssetsDir, pack.file), glb);
    fs.writeFileSync(path.join(localAssetsDir, pack.file), glb);
    glbTotalBytes += glb.length;
    manifestScenes.push({ name: pack.name, file: pack.file, bytes: glb.length });
    console.log(
      `  [bake-glb] ${pack.file.padEnd(20)} -> ${(glb.length / 1024).toFixed(1)} KB (${Date.now() - t0}ms)`
    );
  }

  const sceneManifest = {
    schemaVersion: 1,
    slug: args.slug,
    version: args.version,
    scenes: manifestScenes,
  };
  const manifestJson = JSON.stringify(sceneManifest, null, 2);
  fs.writeFileSync(path.join(r2AssetsDir, 'scene-manifest.json'), manifestJson);
  fs.writeFileSync(path.join(localAssetsDir, 'scene-manifest.json'), manifestJson);

  // Measure combined asset pack size (PBR WebP + GLB) against <= 6.0 MB budget
  let combinedBytes = 0;
  for (const entry of fs.readdirSync(r2AssetsDir)) {
    const st = fs.statSync(path.join(r2AssetsDir, entry));
    if (st.isFile()) combinedBytes += st.size;
  }
  const combinedMb = combinedBytes / (1024 * 1024);
  console.log(
    `[bake-glb] Complete! GLB Pack: ${(glbTotalBytes / 1024).toFixed(1)} KB | Combined Assets: ${combinedMb.toFixed(2)} MB (Budget <= ${args.budgetMb.toFixed(2)} MB)`
  );
  if (combinedMb > args.budgetMb) {
    throw new Error(`COMBINED ASSET BUDGET EXCEEDED: ${combinedMb.toFixed(2)} MB > ${args.budgetMb} MB`);
  }
}

main();
