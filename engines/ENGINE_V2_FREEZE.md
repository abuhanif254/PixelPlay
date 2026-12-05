# Spielcade Engine v2.0 — Frozen Core API Contract

**Status:** Frozen Production Release (`workspace.package.version = "2.0.0"`)  
**Reference Flagship:** `Cyber-Canyon Drift v1.0.0` (`https://spielcade.com/games/cyber-canyon-drift`)

This document locks the reusable Rust + WebGPU/WebGL2 crate architecture for all upcoming Spielcade Originals (Flagship Game #2 and beyond).

---

## 1. Frozen Workspace Crates

| Crate | Responsibility | Key Public Exports |
| :--- | :--- | :--- |
| **`spielcade-abi`** | Polyglot WASM ABI & deterministic anti-cheat | `InputState`, `TelemetrySnapshot`, `compute_deterministic_run_digest` (golden parity with TypeScript & C++20) |
| **`spielcade-physics`** | Deterministic 120 Hz `rapier3d 0.22` (`enhanced-determinism`) | `PhysicsWorld`, `SurfaceMaterial`, `VehicleConfig`, `VehicleRig`, `WheelVisualState`, `VehicleTelemetry`, `PHYSICS_FIXED_DT` |
| **`spielcade-scene`** | Zero-bloat binary glTF 2.0 (`.glb`) scene graph & culling | `load_glb_scene`, `GlbScene`, `GlbNode`, `GlbMesh`, `GlbCollider`, `SceneGraph`, `Aabb`, `Frustum` |
| **`spielcade-engine`** | Multi-pass linear HDR `wgpu 24` renderer (WebGPU + WebGL2) | `PbrRenderer`, `PbrVertex`, `MeshData`, `InstanceRaw`, `DynamicLight`, `MaterialUniforms`, `MaterialTextureSlot`, `ParticleVertex`, `Camera`, `FramePacer` |

---

## 2. Coordinate & Shader Parity Conventions

- **Right-Handed World Frame:** `+Z` Forward, `+Y` Up, `-X` Screen-Right (`forward × up`), `+X` Screen-Left (`up × forward`).
- **Dual Backend Budgets:**
  - Primary WebGPU (`--features webgpu`): `<= 1,536 KB` Brotli-11 (Flagship #1: `~339 KB`)
  - WebGL2 Fallback (`--features webgl-fallback`): `<= 2,048 KB` Brotli-11 (Flagship #1: `~785 KB`)
  - Streamed PBR + `.glb` Asset Pack: `<= 6.0 MB` total immutable on Cloudflare R2 (`cdn.spielcade.com`)
- **Cross-Backend WGSL Invariants (enforced in `spielcade-abi` unit tests):**
  - Max 4 bind groups (`@group(0..3)`), max 10 vertex attributes, zero storage buffers in fragment stages (32-light array uses 2,208-byte uniform buffer).
  - All `textureSample` / `textureSampleCompareLevel` calls execute in uniform control flow.
  - All WebP PBR textures decoded via Worker `OffscreenCanvas` keep opaque `A = 255` to prevent premultiplied alpha loss.

---

## 3. Drop-In Blender `.glb` Asset Contract

Drop custom artist-authored `.glb` scenes into `assets-raw/<slug>/models/` and run `tools/bake-glb-pack.mjs` / `tools/publish-r2.mjs` with **zero engine code changes**:
- **Named Articulated Vehicle Nodes:** `Chassis`, `Canopy_Glass`, `Carbon_Aero`, `Active_Wing`, `Brake_Disc`, `Headlights`, `Taillights`, `Tire`, `Rim`
- **Named World Prop Nodes:** `Chevron_Sign`, `Tunnel_Arch`, `Bridge_Pylon`, `Bollard_Dynamic`
- **Automatic Physics Colliders:** Any node ending in `_COL` or `_col` is stripped from visual rendering and extracted directly into world-space `GlbScene.colliders`.
