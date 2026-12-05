# Step-by-Step Blender `.glb` Asset Guide — Spielcade Engine v2.0

This guide walks you from **installing Blender** to **seeing your custom 3D hypercar and canyon props live at 60 FPS on `https://spielcade.com/games/cyber-canyon-drift`** with **zero code changes**.

---

## Step 1 — Install Free Blender 4.x (2 Minutes)

1. Download **Blender 4.2+ (LTS)** for Windows (free, open-source) from [blender.org/download](https://www.blender.org/download/).
2. Install with default settings (typically `C:\Program Files\Blender Foundation\Blender 4.2\blender.exe`).

---

## Step 2 — Choose Your Fastest Workflow

### Option A: 1-Click Starter Template (Build & Sculpt From Exact Spielcade Dimensions)
Run our included Blender Python studio generator script once in PowerShell:

```powershell
& "C:\Program Files\Blender Foundation\Blender 4.2\blender.exe" --background --python tools/blender/generate_spielcade_assets.py
```

This creates two ready-to-edit Blender files in `assets-raw/cyber-canyon-drift/blender/`:
- `vx09_hypercar.blend` — complete hypercar with every exact node name, pivot, UV map, and `_COL` collider pre-configured.
- `canyon_props.blend` — `Chevron_Sign`, `Tunnel_Arch`, `Bridge_Pylon`, `Bollard_Dynamic`, and `Tunnel_Arch_COL`.

Open either `.blend` file in Blender, sculpt/replace any part visually, and jump straight to **Step 4 (Export)**.

---

### Option B: Import Any Free CC0 / Sketchfab Hypercar `.glb` (10 Minutes, AAA Look!)
1. Download a free **CC0 or CC-BY** low/mid-poly sports car `.glb` (recommended target: **5,000–25,000 triangles**, e.g. from Sketchfab, Poly Pizza, or BlenderKit).
2. Open Blender → press `A` then `Delete` to clear the default cube/camera/light.
3. Click **`File → Import → glTF 2.0 (.glb/.gltf)`** and import your car.
4. **Orient & Scale the Car to Spielcade's Exact Frame:**
   - Press `N` to open the **Item Transform** sidebar.
   - Select all car parts (`A`).
   - Rotate so the **front nose of the car points toward `-Y` in Blender** (when exported with `+Y Up`, Blender `-Y` becomes glTF **`+Z` Forward**!).
   - Scale the car in **meters** so it matches the VX-09 suspension wheelbase:
     - **Width (`X`):** `~2.0 – 2.2 m`
     - **Length (`Y` in Blender / `Z` in game):** `~4.6 – 4.9 m`
     - **Height (`Z` in Blender / `Y` in game):** `~1.10 – 1.25 m`
   - Move the car vertically so the **bottom of the tires sits cleanly on `Z = 0`** (the Blender grid floor).
   - Select everything (`A`) → press **`Ctrl + A` → `All Transforms`** (crucial!).
5. **Split & Rename Parts in the Outliner (Top-Right Panel):**
   Double-click object names in the Outliner to match the Spielcade hot-swap slots (only include the parts you want to replace — any missing parts automatically keep the built-in mesh):
   - **`Chassis`** — main painted car body
   - **`Canopy_Glass`** — windshield & cabin glass
   - **`Carbon_Aero`** — front splitter, side skirts, diffuser, rear wing struts
   - **`Active_Wing`** — rear spoiler blade only (**set Origin to wing hinge** via `Right-Click → Set Origin → Origin to Geometry`, then move to `(0, 0, 0)` so the engine pivots Airbrake/DRS cleanly!)
   - **`Headlights`** — front DRL/headlight lenses
   - **`Taillights`** — rear brake lightbar
   - **`Tire`** — **one** single tire centered at world origin `(0, 0, 0)`, axle along `X`, radius `~0.39 m` (the engine automatically instances it at all 4 Rapier3D suspension hubs!)
   - **`Rim`** — **one** single wheel rim centered at `(0, 0, 0)`, axle along `X`, radius `~0.285 m`
   - **`Brake_Disc`** — **one** single brake rotor centered at `(0, 0, 0)`, axle along `X`, radius `~0.215 m`
   - **`Chassis_COL`** *(optional)* — simple low-poly collision box (`_COL` suffix is stripped from rendering and used for physics).

---

## Step 3 — UV & Shading Quick Check (30 Seconds)

Before exporting, check these three items so PBR clearcoat & reflections shine cleanly:
1. **Smooth Shading:** Select curved body parts (`Chassis`, `Canopy_Glass`, `Tire`, `Rim`) → Right-click → **`Shade Auto Smooth`**.
2. **UV Maps Exist:** Select each mesh → **Object Data Properties (green triangle icon) → UV Maps** → ensure at least one UV map exists. (If missing: press `Tab` → `A` → `U` → **`Smart UV Project`** → `Tab`.)
3. **Triangle Budget:** Keep total vehicle triangles under **`~35,000 tris`** and total `.glb` file size under **`3.5 MB`** so combined assets (18 PBR textures + `.glb` packs) stay under our **`6.0 MB`** 60 FPS edge CDN gate.

---

## Step 4 — Exact Blender `.glb` Export Settings

1. Click **`File → Export → glTF 2.0 (.glb/.gltf)`**.
2. Save to:
   - Car: `assets-raw/cyber-canyon-drift/models/vx09_hypercar.glb`
   - Props: `assets-raw/cyber-canyon-drift/models/canyon_props.glb`
3. Set these **exact checkboxes** on the right-hand export panel:
   - **Format:** `glTF Binary (.glb)`
   - **Include → Limit to:** *(check `Selected Objects` if you only want exported parts, or leave unchecked for whole scene)*
   - **Transform → `+Y Up`:** **CHECKED**
   - **Data → Mesh → Apply Modifiers:** **CHECKED**
   - **Data → Mesh → UVs:** **CHECKED**
   - **Data → Mesh → Normals:** **CHECKED**
   - **Data → Mesh → Tangents:** **CHECKED**
   - **Data → Compression (Draco):** **UNCHECKED** *(important — our zero-bloat Rust loader decodes raw glTF 2.0 binary directly without a 400 KB Draco WASM decoder!)*

---

## Step 5 — Validate, Preview & Publish Live in 1 Command

Open PowerShell in `c:\Next Project\Online Free Games\browser-games-platform`:

```powershell
# 1. Validate your Blender export (checks node names, dimensions, triangle count & Draco):
pnpm spielcade:swap-glb -- --check-only

# 2. Stage immutable v1.0.1 release & publish directly to Cloudflare R2 (cdn.spielcade.com):
$env:CLOUDFLARE_ACCOUNT_ID = "4e9c8754a1e1fea2a05f4fbbc27f6f0b"
pnpm spielcade:swap-glb -- --publish

# 3. Push the bumped manifest to GitHub -> Cloudflare auto-deploys spielcade.com:
git add games/cyber-canyon-drift/manifest.json games/registry.ts
git commit -m "assets(cyber-canyon-drift): swap custom Blender hypercar & props (.glb)"
git push origin main
```

That's it — zero Rust recompilation, zero frontend edits, instant immutable CDN rollout!
