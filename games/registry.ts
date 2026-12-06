// AUTO-GENERATED FILE. DO NOT EDIT DIRECTLY.
// Run 'pnpm --filter @spielcade/games generate-registry' to rebuild.
import type { GamePluginManifest, GameEngineType } from '@spielcade/wasm-abi';

export type { GamePluginManifest, GameEngineType };

export interface GameConfig {
  title: string;
  category: string;
  engine?: GameEngineType;
  wasmVersion?: string;
  assetCdnBase?: string;
  accentColor?: string;
  aspectRatio?: '16:9' | '4:3' | '9:16' | 'auto';
  orientation?: 'landscape' | 'portrait';
  rating?: number;
  description?: string;
  image?: string;
  lore?: string;
  strategy?: string;
  tips?: string[];
  keyboardControls?: Record<string, string>;
  gamepadControls?: Record<string, string>;
  touchControls?: Record<string, string>;
  faqs?: { q: string; a: string }[];
  tags?: string[];
  screenshots?: string[];
  developer?: string;
  releaseDate?: string;
  platform?: string;
}

/**
 * Modular WASM Plugin System v2 Manifest Registry.
 * Dropping a valid `games/<slug>/manifest.json` and running `generate-registry`
 * automatically activates the route, edge allowlist, sitemap, dynamic accent theme,
 * and `<WasmGameHost />` with ZERO changes to core Next.js files.
 */
export const gamesManifestRegistry: Record<string, GamePluginManifest> = {
  "cyber-canyon-drift": {
    "schemaVersion": 1,
    "slug": "cyber-canyon-drift",
    "title": "Cyber-Canyon Drift",
    "category": "3D Racing",
    "status": "active",
    "developer": "Spielcade Studio",
    "releaseDate": "2026-12-05",
    "aspectRatio": "16:9",
    "orientation": "landscape",
    "coverImage": "/games/cyber-canyon-drift/cover.webp",
    "screenshots": [
      "/games/cyber-canyon-drift/cover.webp"
    ],
    "tags": [
      "3D Racing",
      "Drift",
      "WebGPU",
      "Rust",
      "Time-Trial",
      "60FPS",
      "Ghost Racing"
    ],
    "keyboardControls": {
      "W / ↑": "Accelerate",
      "S / ↓": "Brake / Reverse",
      "A / D or ← / →": "Precision Steer",
      "Space": "Initiate & Hold Drift",
      "Shift": "Nitro Overdrive",
      "C": "Switch Camera View",
      "R": "Instant Run Restart",
      "Esc": "Pause / Resume"
    },
    "gamepadControls": {
      "RT / LT": "Throttle / Brake",
      "Left Stick": "Analog Steering",
      "A / X": "Hold Drift",
      "B / RB": "Nitro Overdrive"
    },
    "touchControls": {
      "◀ / ▶": "Left / Right Steering",
      "GAS": "Full Throttle",
      "DRIFT": "Initiate Rear Slip",
      "NITRO": "Engage Overdrive"
    },
    "theme": {
      "accent": "#00E5FF",
      "accentGlow": "rgba(0, 229, 255, 0.35)"
    },
    "runtime": {
      "engine": "rust-wgpu",
      "wasmVersion": "2.5.0",
      "assetCdnBase": "https://cdn.spielcade.com/games/cyber-canyon-drift",
      "wasmEntrypoint": "game.wasm",
      "jsGlueEntrypoint": "game.js",
      "webgl2WasmEntrypoint": "game_webgl2.wasm",
      "webgl2JsGlue": "game_webgl2.js",
      "bootstrapBudgetKb": 1536,
      "isolationMode": "offscreen-worker",
      "supportsWebGpu": true,
      "supportsWebGl2Fallback": true,
      "requiresPointerLock": false,
      "supportsGamepad": true,
      "targetFps": 60
    },
    "antiCheat": {
      "scoreMode": "higher-is-better",
      "minRunDurationMs": 15000,
      "maxScorePerSecond": 2500,
      "maxAbsoluteScore": 250000
    },
    "editorial": {
      "tagline": "Monsoon wet-asphalt 3D drift time-trial powered by Spielcade Engine v2.0 (Rust, WebGPU & 120 Hz Rapier3D physics).",
      "lore": "THE KURO-VESPER RIFT — SECTOR 09 MONSOON CORRIDOR\n\nCarved three hundred meters beneath the coastal cloud deck of Neo-Kagoshima, the Kuro-Vesper Rift was originally engineered in 2071 as a pressurized subterranean geothermal freight artery. Massive basalt retaining walls were laser-scored to channel monsoon runoff into hydroelectric turbines, while elevated titanium gantries carried mag-lev optical telemetry trunks between coastal server arcologies. When automated drone freight migrated to upper-altitude orbital tubes, the 1.8-kilometer closed basalt loop was left abandoned to permanent coastal mist, standing rain pools, and the hum of leftover grid relays.\n\nThat silence lasted less than six months. Underground chassis engineers from the Pacific Drift Syndicate discovered that the rift's rain-glazed volcanic asphalt created a razor-thin friction envelope unlike any dry track on Earth. Standing puddles drop surface roughness to near-mirror smoothness while adjacent dry tire grooves bite hard enough to snap a chassis back into line. Combined with eight-degree natural banking and twelve still-active optical timing gantries along the canyon floor, Sector 09 became the ultimate proving ground for human precision against predictive telemetry ghosts.\n\nTHE VX-09 OBSIDIAN VIPER\n\nEvery pilot entering Cyber-Canyon Drift commands the VX-09 Obsidian Viper — a custom widebody electric-turbine drift prototype designed specifically for high-slip wet-asphalt time trials. Rather than relying on heavy mechanical differentials, the VX-09 pairs dual independent rear hub-turbines with a matte-obsidian titanium monocoque and a high-downforce swan-neck GT wing.\n\nDuring normal grip driving, torque vectoring keeps the Viper planted at speeds up to 265 km/h. The instant a pilot initiates a drift, rear slip controllers deliberately release lateral bite, swinging the tail between twenty and forty-five degrees while channeling regenerative kinetic energy directly into the twin plasma Nitro Overdrive capacitors. Those cyan and crimson lightbars aren't merely cosmetic: left cyan rails mark outer braking lines while right crimson barriers signal tightening cliffside walls through thick canyon mist.\n\nTHE HOLOGRAPHIC GHOST LEAGUE\n\nIn the Kuro-Vesper Rift, there is no rubber-banding AI and no traffic clutter. Every competitive run pits you head-to-head against a live translucent Fresnel hologram projected directly onto the wet highway ahead of your hood. On your maiden run, you chase the Studio Par Ghost — a clean 64-second benchmark pace carved by Spielcade's test drivers. The moment you cross Lap 2 and establish a verified Personal Best, your own telemetry line is quantized and synced to your Spielcade cloud slot, letting you race your own best drift angles millimeter-for-millimeter on every future session.\n\nBUILT NATIVE IN RUST, WEBASSEMBLY & WEBGPU\n\nCyber-Canyon Drift is the flagship title of Spielcade 2.0's exclusive 3D architecture. Rather than wrapping a heavy JavaScript scene graph on the browser's main thread, the entire physically based rendering pipeline, deterministic 120 Hz Rapier3D vehicle simulation, 2-cascade PCF directional shadow atlas, Split-Sum PBR IBL, and holographic ghost engine are compiled from lean Rust and wgpu into a compact Brotli WebAssembly binary. Rendering executes inside an isolated OffscreenCanvas Web Worker for locked 60 FPS frame pacing with zero main-thread stutter, paired with a zero-download WebAudio v2 engine synthesis soundscape that reacts instantaneously to RPM, wet-tire slip, turbo blow-off, and Nitro Overdrive.\n\n3D ASSETS & PBR ATTRIBUTION\n\nBase supercar bodywork adapted from \"CarConcept\" (Khronos glTF-Sample-Assets, © Eric Chadwick / Darmstadt Graphics Group, licensed under CC-BY 4.0 — re-conditioned in Blender 5.3 for Spielcade's articulated 9-slot SceneGraph with custom active GT aero wing). Photographed environment PBR materials (\"asphalt_track\", \"cliff_side\", \"leafy_grass\", \"brushed_concrete_04\", \"metal_plate_02\") sourced from Poly Haven (CC0 Public Domain).",
      "mechanics": "120 HZ RAPIER3D SUSPENSION & PACEJKA SIMCADE DRIFT PHYSICS\n\nCyber-Canyon Drift v1.0 runs on Spielcade Engine v2.0's deterministic 120 Hz Rapier3D rigid-body vehicle simulation (two physics substeps per 60 Hz render frame). The VX-09 Obsidian Viper Mk.II rides on four independent raycast spring-damper wheel assemblies with asymmetric bump and rebound damping, front and rear anti-roll bars, forward brake-dive and throttle-squat weight transfer, Pacejka Magic Formula combined-slip tires, and a 6-speed automatic gearbox.\n\nHolding W (or Right Trigger on a gamepad) delivers punchy launch torque across all six gears up to 274 km/h natural cruise speed while illuminating the live RPM tachometer and 2-Axis G-Force meter. Pressing Space above 65 km/h initiates controlled rear slip: subtle counter-steer stability assist keeps wide 35–45 degree drifts thrilling on keyboards, gamepads, and touch controls while preserving authentic momentum. Under heavy braking, the articulated Active GT Rear Wing pitches +26 degrees into high-downforce Airbrake mode as all four carbon-ceramic brake rotors glow incandescent orange-red and lay persistent 3D vulcanized rubber skidmarks across the wet tarmac.\n\nDRIFT MULTIPLIER ECONOMY, NITRO OVERDRIVE & SURFACE PHYSICS\n\nHolding an unbroken slip angle above 9 degrees builds your Unbanked Drift Pool, climbs your Drift Multiplier from 1.0x up to 4.0x, fills your Nitro Overdrive capacitor, and erupts thick volumetric drift smoke from the rear tires. Straightening the nose cleanly banks the amplified chain permanently into your score, while slamming hard into steel canyon guardrails triggers contact-manifold sparks and shatters 70% of unbanked drift points.\n\nEvery triangle of the 1.68 km highway carries a physical surface material tag: raised 3D Apex Curbs send rhythmic suspension vibration and rumble audio through the chassis, while Standing Rain Puddles lower tire grip and kick up dense rooster-tail spray plumes. Tap Left Shift (or Gamepad B / RB) on straight exits to flatten the Active GT Rear Wing into low-drag DRS mode, unleash twin plasma exhaust flames up to 351 km/h, and chain across the six glowing razor-lime Apex Boost Pads (+24% Nitro, real 3D forward impulse, +350 bonus points). Clipping any of the 24 knockable dynamic trackside safety bollards sends them tumbling across the circuit for a +75 style bonus.\n\nCIRCUIT LANDMARKS & SECTOR-BY-SECTOR RACING LINE (2 LAPS, 24 GATES)\n\nCarve two full laps (24 monotonic checkpoint gates) through 16 frustum-culled canyon sectors featuring sweeping 8-degree banked volcanic basalt bends lined with 72 reflective hairpin chevron signs, a 155-meter illuminated ribbed concrete canyon tunnel bathed in overhead LED lighting, and a dramatic 195-meter open-gorge cable-stayed suspension bridge suspended beneath four 44-meter concrete A-frame pylons.\n\nSectors 1 through 3 (The Monsoon Descent): Launch cleanly off the start grid in 1st gear, hold full throttle through the first sweeping downhill left-hander, and clip the inside apex rumble curb to set up a smooth 25-degree slide across Boost Pad 1.\n\nSectors 4 through 6 (Concrete Canyon Tunnel & Hairpin Entry): Brake briefly before entering the 155-meter illuminated concrete tunnel to pitch weight onto the front axle and deploy the Active Airbrake Wing, then whip the tail cleanly under the strobing overhead LED strips without grazing the outer barrier.\n\nSectors 7 through 9 (Cable-Stayed Suspension Bridge Gorge): As the volcanic canyon walls drop away into the misty twilight chasm, unleash Nitro Overdrive across the 195-meter cable-stayed bridge deck beneath four towering 44-meter pylons while dodging knockable apex bollards for bonus points.\n\nSectors 10 through 12 (Viaduct Straight & Final Corkscrew): Chain Boost Pads 5 and 6 down the rain-slicked viaduct, link one final controlled 4.0x drift through Sector 11, and straighten the nose before Checkpoint 24 to bank your full multiplier and capture the maximum time bonus.\n\n4-MODE MOTORSPORT CAMERAS & CRYPTOGRAPHIC VERIFICATION\n\nPress C (or click the camera badge in the control deck) anytime to cycle between Dynamic Chase, Wide Drift, Hood, and road-hugging Bumper Cam. Crossing Checkpoint 24 automatically triggers a 360-degree cinematic Orbit Finish showcase while WebAssembly computes your deterministic telemetry digest for HMAC-SHA256 server verification on the Realtime Global Arena.",
      "tips": [
        "Initiate drifts early before apex entry with Space to build a 4.0x multiplier while recharging Nitro Overdrive.",
        "Straighten your nose cleanly after each corner to bank your unbanked drift chain before risking a high-speed barrier scrape.",
        "Save Nitro Overdrive for straight exits and chain it directly across the 6 glowing razor-lime Apex Boost Pads.",
        "Press C (or click the camera pill) to switch between Chase, Wide Drift, Hood, and road-hugging Bumper Cam — crossing the finish line triggers a 360-degree Orbit showcase.",
        "Hit R anytime after a mistake for a zero-latency reset against your translucent holographic Ghost Rival."
      ],
      "changelog": [
        {
          "version": "2.5.0",
          "date": "2026-12-05",
          "notes": [
            "Cinematic Open-World Scenic 3D Overhaul: added 6 live GPU-instanced real 3D AI opponent supercars (Pearl White, Giallo Gold, Cobalt Sapphire, Racing Emerald, Papaya Orange, Liquid Titanium) with spinning forged alloy wheels, smooth lane-weaving, elastic bumper collisions & Clean Overtake bonuses.",
            "Rebuilt world scenery with Blender 5.3 architectural buildings (`Coastal_Villa`, `Modern_Tower`, `Pit_Grandstand` with reflective glass curtain walls & warm interior sunset lights), 160+ instanced alpine `Pine_Tree` evergreens, sunlit rolling green valley fields powered by Poly Haven CC0 `leafy_grass`, pulled-back tri-slope granite/grass mountains, and a 360-degree panoramic distant alpine mountain range.",
            "Replaced robotic sawtooth audio with WebAudio Travel-Vibe Studio Engine v3.0: chill 92 BPM Felt Rhodes electric piano Maj9/Add9 road-trip soundtrack with stereo ambient echo, natural mountain wind rush & tire-on-tarmac rolling hum, warm tube-saturated grand-tourer exhaust purr, and soft organic foley.",
            "Upgraded Rapier3D vehicle physics (`spielcade-physics`) to realistic grand-tourer behaviour: 7-speed close-ratio DCT gearbox, smooth analog throttle/brake ramps, ABS brake pulsing, true Ackermann steering with progressive high-speed lock narrowing, natural off-throttle engine braking, expressive pitch/roll suspension, and proportional ESC drift catch."
          ]
        },
        {
          "version": "2.0.0",
          "date": "2026-12-05",
          "notes": [
            "True AAA Real 3D Asset & Photorealistic Lighting Overhaul: replaced procedural car body with the artist-modeled Khronos `CarConcept` exotic supercar (CC-BY 4.0, Eric Chadwick / Darmstadt Graphics Group / Khronos glTF-Sample-Assets) conditioned in Blender 5.3 across all 9 Spielcade SceneGraph slots with metallic carmine-crimson clearcoat, outward forged split-Y alloy rims, ceramic brake discs, and articulated swan-neck GT rear wing.",
            "Upgraded environment materials to real photographed CC0 Poly Haven 3D scanned PBR maps (`asphalt_track`, `cliff_side`, `brushed_concrete_04`, `metal_plate_02`).",
            "Rebuilt lighting & track surface realism: Golden-Hour Sunset breaking under Storm Clouds (matching skybox, Split-Sum HDR IBL & 2-Cascade CSM sun shadows), alternating FIA painted red-and-white apex rumble curbs, weathered galvanized W-beam highway guardrails with spaced roadside cat-eye reflectors, and sleek motorsport sector timing arches.",
            "Locked 60 FPS performance recovery: added per-batch AABB frustum culling on instanced props in both CSM shadow and main passes, 8.6x leaner `canyon_props.glb` geometry, and 10-light nearest high-impact Forward+ light budgeting."
          ]
        },
        {
          "version": "1.1.0",
          "date": "2026-12-05",
          "notes": [
            "Custom Blender .glb asset swap deployed (9 vehicle mesh slots, 4 modular world prop slots, 3.38 MB total asset pack)."
          ]
        },
        {
          "version": "1.0.0",
          "date": "2026-12-05",
          "notes": [
            "Cyber-Canyon Drift v1.0.0 Production Launch & Spielcade Engine v2.0 Core Freeze (`spielcade-abi`, `spielcade-physics`, `spielcade-scene`, `spielcade-engine` locked at v2.0.0).",
            "Combines 18 hardware-mipmapped PBR textures, deterministic 120 Hz Rapier3D 4-wheel Pacejka suspension physics, 2-cascade PCF directional shadows, Split-Sum PBR IBL, 32-light Forward+ array, binary glTF 2.0 SceneGraph, GPU instancing, persistent 3D tire skidmarks, volumetric drift smoke, and WebAudio v2 inside a sub-340 KB Brotli WebGPU binary.",
            "Smooth asphalt-to-puddle skidmark color blending, zero-warning release audit, updated v1.0.0 racing manual, and Studio Engineering Devlog #5 published."
          ]
        },
        {
          "version": "0.9.0",
          "date": "2026-12-05",
          "notes": [
            "Spielcade Engine v2.0 Milestone 5: Added GPU Alpha-Blended Decal (`fs_skidmark` with hardware depth bias) and Volumetric Smoke (`fs_smoke`) pipelines to `spielcade-engine`.",
            "Engineered persistent 4-wheel terrain-conforming 3D tire skidmark ribbons (up to 2,200 pooled quads driven by live Rapier3D Pacejka slip angles, wheel load & surface material) alongside billowing volumetric drift tire smoke and puddle rooster-tail spray plumes.",
            "Upgraded WebAudio synth engine to v2: 3-oscillator V10/cyber-turbine harmonic stack, pressurized turbo blow-off valve (BOV) on high-RPM shifts & Nitro release, slip-angle-driven tire screech, standing puddle splash, and dedicated low-frequency apex curb suspension thump.",
            "Expanded camera rig to 4 switchable modes (Chase, Wide Drift, Hood, Road-Hugging Bumper) plus automatic 360-degree Orbit Finish showcase, and added live 2-Axis G-Force Meter, Drift Angle readout & one-click Camera switcher to the cockpit HUD."
          ]
        },
        {
          "version": "0.6.0",
          "date": "2026-12-05",
          "notes": [
            "Spielcade Engine v2.0 Milestone 4: Launched reusable `spielcade-scene` crate with zero-bloat binary glTF 2.0 (`.glb`) multi-node importer, automatic `_COL` physics collider extraction, hierarchical `SceneGraph`, and 6-plane Gribb-Hartmann camera & shadow frustum culling.",
            "Added GPU Hardware Instancing (`vs_instanced` + `vs_shadow_instanced`) rendering 24 live Rapier3D dynamic safety bollards, 72 hairpin reflective chevron warning signs, 34 continuous ribbed concrete canyon tunnel arches, and 4 towering 44m cable-stayed suspension bridge pylons in 4 single draw calls with full CSM shadows.",
            "Split the 1.68 km canyon world into 16 spatially frustum-culled chunks featuring an illuminated 155m concrete canyon tunnel with overhead LED lighting and a 195m open-gorge cable-stayed suspension bridge.",
            "Upgraded the VX-09 Obsidian Viper hypercar to a live hierarchical `SceneGraph` with speed/brake/nitro-articulated Active GT Rear Wing (Airbrake + DRS), incandescent glowing carbon-ceramic brake discs, and zero-stall Dedicated Web Worker `.glb` streaming."
          ]
        },
        {
          "version": "0.5.0",
          "date": "2026-12-05",
          "notes": [
            "Spielcade Engine v2.0 Milestone 3: Added real-time 2-Cascade PCF Directional Shadow Map (texel-snapped Near 0-42m + Far 42-165m Depth32Float atlas with 4-tap rotated Poisson PCF across car, gantries, cliffs, streetlamps, and dynamic bollards).",
            "Added startup GPU Split-Sum PBR Image-Based Lighting baker (32x32 Diffuse Irradiance Cubemap, 5-mip 128x128 GGX Prefiltered Specular Cubemap, and 2D BRDF Integration LUT) for true automotive clearcoat and wet-puddle reflections.",
            "Upgraded PBR shader to a 32-Light Dynamic Forward+ Array featuring dual 6-DOF car headlight spotlights (pitching live with Rapier3D suspension), dynamic brake/nitro glow, and 36 cantilevered highway streetlamps casting warm sodium and cyan light pools."
          ]
        },
        {
          "version": "0.4.0",
          "date": "2026-12-04",
          "notes": [
            "Spielcade Engine v2.0 Milestone 2: Integrated deterministic 120 Hz Rapier3D physics engine (`spielcade-physics`) with BVH surface-tagged track trimesh, continuous low-friction guardrail colliders, and 24 knockable 6-DOF trackside safety bollards.",
            "Replaced 2D kinematic car physics with a true 6-DOF 4-wheel raycast suspension `VehicleRig`: asymmetric bump/rebound damping, anti-roll bars, forward brake-dive & throttle-squat weight transfer, Pacejka Magic Formula combined-slip tires, and Simcade Drift stability assist.",
            "Added 3D raised apex rumble curbs, contact-manifold barrier sparks, standing puddle hydroplane spray, live 6-speed gearbox & RPM tachometer HUD, and RPM-driven WebAudio engine synthesis."
          ]
        },
        {
          "version": "0.3.1",
          "date": "2026-12-04",
          "notes": [
            "Track geometry overhaul: smoothed sweeping 1.68 km canyon circuit (>= 34m minimum turn radius) with seamless periodic cliff walls and mathematically verified zero cliff-on-road overlaps.",
            "Upgraded 1024px wet asphalt PBR maps to smooth micro-grained motorway tarmac with organic standing rain puddles, and refined volcanic basalt cliffs to natural warped sedimentary strata."
          ]
        },
        {
          "version": "0.3.0",
          "date": "2026-12-04",
          "notes": [
            "Spielcade Engine v2.0 Milestone 1: Replaced per-pixel procedural shader FBM loops with 6 hardware-mipmapped seamless PBR texture sets (1024px Wet Asphalt, 1024px Volcanic Basalt, 512px W-Beam Steel Guardrails, Brutalist Concrete Gantries, 2x2 Twill Forged Carbon, and Metallic-Flake Obsidian Paint).",
            "Upgraded PbrVertex to MikkTSpace-compatible tangent + bitangent handedness with full tangent-space normal mapping and packed glTF 2.0 ORM maps streamed off-main-thread via Dedicated Web Worker createImageBitmap.",
            "Engineered locked 60 FPS GPU performance recovery: Early-Z Skybox rejection, Quarter-Res Dual-Kawase HDR Bloom, FXAA 3.11 edge smoothing, and automatic FramePacer dynamic resolution scaling."
          ]
        },
        {
          "version": "0.2.0",
          "date": "2026-12-04",
          "notes": [
            "Phase 4B AAA Visual Overhaul: Multi-pass offscreen HDR render pipeline with Separable Neon Bloom, Nitro speed vignette, and ACES Filmic tone mapping.",
            "Sculpted smooth-shaded VX-09 Obsidian Viper Mk.II hypercar with automotive clearcoat PBR, forged carbon aero package, curved GT wing, 5-spoke concave alloy wheels, and soft under-car wet-asphalt contact shadow.",
            "Added procedural stormy twilight skybox, 7-tier dark volcanic wet-basalt canyon cliffs, brushed steel guardrails with razor-thin embedded LED guides, and single-draw-call 3D VFX (hot drift sparks, wet tire spray, crimson tail-light trails, and monsoon rain streaks).",
            "Added native binary glTF 2.0 (.glb) loader in spielcade-engine and automated Blender/Meshopt/KTX2 asset pipeline CLI."
          ]
        },
        {
          "version": "0.1.0",
          "date": "2026-12-04",
          "notes": [
            "Flagship 1.0 launch of Cyber-Canyon Drift on Spielcade's custom Rust + wgpu 3D PBR core.",
            "1.8 km monsoon wet-asphalt circuit with dynamic rain-puddle specular reflections, 12 holographic sector gates, and 6 apex boost pads.",
            "Added VX-09 Obsidian Viper hyper-coupe with animated steering wheels, brake/drift lighting, and twin Nitro Overdrive exhaust plumes.",
            "Launched Holographic Ghost Rival system (built-in Studio Par Ghost + Supabase Cloud Save Personal Best replay) and zero-download WebAudio synth engine."
          ]
        }
      ],
      "devlogSlug": "spielcade-engine-v2-rapier3d-csm-gltf-v1-launch"
    }
  },
  "dhaka-horizon": {
    "schemaVersion": 1,
    "slug": "dhaka-horizon",
    "title": "Dhaka Horizon",
    "category": "Open-World Sandbox",
    "status": "active",
    "developer": "Spielcade Studio",
    "releaseDate": "2026-12-06",
    "aspectRatio": "16:9",
    "orientation": "landscape",
    "coverImage": "/games/dhaka-horizon/cover.webp",
    "screenshots": [
      "/games/dhaka-horizon/cover.webp"
    ],
    "tags": [
      "Open World",
      "Dhaka",
      "Sandbox",
      "WebGPU",
      "Rust",
      "3D Driving",
      "60FPS"
    ],
    "keyboardControls": {
      "W / ↑": "Accelerate",
      "S / ↓": "Brake / Reverse",
      "A / D or ← / →": "Steer",
      "Space": "Handbrake / Drift",
      "Shift": "Turbo Boost",
      "I": "Toggle Engine Ignition",
      "N / Tab": "Next Radio Station",
      "C": "Switch Camera View",
      "R": "Respawn at Spawn Crossroad",
      "Esc": "Pause / Resume"
    },
    "gamepadControls": {
      "RT / LT": "Throttle / Brake",
      "Left Stick": "Analog Steering",
      "A / X": "Handbrake / Drift",
      "B / RB": "Turbo Boost"
    },
    "touchControls": {
      "◀ / ▶": "Left / Right Steering",
      "GAS": "Throttle",
      "DRIFT": "Handbrake",
      "NITRO": "Turbo Boost"
    },
    "theme": {
      "accent": "#FF8A3D",
      "accentGlow": "rgba(255, 138, 61, 0.35)"
    },
    "runtime": {
      "engine": "rust-wgpu",
      "wasmVersion": "0.1.0",
      "assetCdnBase": "https://cdn.spielcade.com/games/dhaka-horizon",
      "wasmEntrypoint": "game.wasm",
      "jsGlueEntrypoint": "game.js",
      "webgl2WasmEntrypoint": "game_webgl2.wasm",
      "webgl2JsGlue": "game_webgl2.js",
      "bootstrapBudgetKb": 1536,
      "isolationMode": "offscreen-worker",
      "supportsWebGpu": true,
      "supportsWebGl2Fallback": true,
      "requiresPointerLock": false,
      "supportsGamepad": true,
      "targetFps": 60
    },
    "antiCheat": {
      "scoreMode": "higher-is-better",
      "minRunDurationMs": 5000,
      "maxScorePerSecond": 2500,
      "maxAbsoluteScore": 250000
    },
    "editorial": {
      "tagline": "Infinite procedural Dhaka open-world sandbox on Spielcade Engine v3.0 (Rust/WASM, WebGPU, hecs ECS & 120 Hz Rapier3D).",
      "lore": "## Welcome to Dhaka Horizon\n\n**Dhaka Horizon** is an endless, browser-native 3D open-world sandbox inspired by the vibrant architecture, bustling bazaars, leafy avenues, and sunlit roadside fields of Dhaka — engineered from scratch in Rust, WebAssembly, WebGPU (`wgpu`), `hecs` ECS, and 120 Hz Rapier3D physics.\n\n### Living Districts Under a 24-Hour Tropical Sky\nEvery `128m × 128m` city block streams seamlessly across a 3-ring spatial grid as you cruise endlessly in any direction:\n- **Gulshan Commercial Hubs** featuring modern glass-curtain Shopping Malls, overhead skyline billboards, and the **Dhaka Metropolitan Police Thana**.\n- **Dhaka Bazaar Quarters** lined with shuttered 2-story shops, striped corrugated rain awnings, Pan & Tong tea stalls, and mobile Fuchka carts.\n- **Dhanmondi Residential Lanes** shaded by terracotta-brick flats with grilled verandas, sky-blue rooftop water tanks, and swaying flame-red Krishnachura, gnarled Banyan, and Coconut Palm trees.\n- **Roadside Park Fields** opening wide sunlit green spaces right beside the avenues.",
      "mechanics": "## Core Sandbox Engine Mechanics (Spielcade Engine v3.0)\n\n### Procedural 2/3/4-Way Dhaka Road Network\nAn infinite stateless road graph guarantees border-exact continuity across every chunk with zero dead-ends, mixing 4-lane **Arterial Boulevards** (`60 km/h`, double yellow centerlines), 2-lane **City Streets** (`40 km/h`), **3-way T-junctions**, and **4-way signalized crossroads** complete with zebra crosswalks and stop lines.\n\n### Multi-Surface 120 Hz Rapier3D Physics\nEvery Ring-0 chunk dynamically attaches a multi-material BVH trimesh separating paved `WetAsphalt` roads (`y = 0.035m`), driveable beveled `+0.16m` black-and-white concrete footpaths (`ApexCurb`), and soft `ParkGrass` playground turf (`y = 0.0m`), paired with exact building collision envelopes.\n\n### Zero-Stall OPFS Caching & GPU Hardware Instancing\nAll modular Blender 5.3 `.glb` kits (`dhaka_buildings.glb`, `dhaka_street_life.glb`, `vx09_hypercar.glb`) and 1024px WebP PBR atlases cache locally inside the browser's Origin Private File System (OPFS) and render via growable GPU hardware instancing plus dedicated alpha-blended Fresnel glass pipelines for smooth 60 FPS exploration.",
      "tips": [
        "Explore an endless procedural Dhaka city streaming seamlessly across 128m × 128m spatial chunks with 2-way streets, 3-way T-junctions, and 4-way signalized crossroads.",
        "Drive over the beveled black-and-white Dhaka curbs onto raised footpaths or veer east into the Roadside Park Field to feel real multi-surface Rapier3D tire physics.",
        "Press I to shut off or ignite your engine, and N/Tab to cycle the Dhaka car radio stations.",
        "Watch the 24-hour Dhaka sun, clouds, wind-swaying Krishnachura & Banyan trees, and monsoon weather evolve in real time."
      ],
      "changelog": [
        {
          "version": "0.1.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 0 (Days 1–4) Complete: Built Spielcade Engine v3.0 core with hecs ECS, infinite 3-Ring 128m × 128m spatial chunk streaming, versioned browser OPFS asset disk caching, alpha-blended Fresnel cabin/mall glass pipelines, GPU vertex wind sway, and 24-hour celestial/weather environment uniforms.",
            "Phase 1 (Days 5–8) Live Preview: Launched deterministic 2-way, 3-way T-junction & 4-way Dhaka Road Graph with A* routing, painted Dhaka yellow/white lane markings, zebra crosswalks, raised +0.16m black-and-white striped footpaths with multi-material Rapier3D colliders, Blender 5.3 Dhaka Buildings Kit (Apartments, Glass Malls, Corner Shops, Police Thana), and Dhaka Street-Life & Trees Kit (Pan Stalls, Fuchka Carts, Billboards, Banners, Benches, Traffic Signals, Krishnachura, Banyan & Coconut Palms)."
          ]
        }
      ]
    }
  }
};

/**
 * Normalized view kept for compatibility with catalog & metadata helpers.
 */
export const gamesRegistry: Record<string, { config: GameConfig; manifest: GamePluginManifest }> = Object.fromEntries(
  Object.entries(gamesManifestRegistry).map(([slug, manifest]) => [
    slug,
    {
      manifest,
      config: {
        title: manifest.title,
        category: manifest.category,
        engine: manifest.runtime.engine,
        wasmVersion: manifest.runtime.wasmVersion,
        assetCdnBase: manifest.runtime.assetCdnBase,
        accentColor: manifest.theme.accent,
        aspectRatio: manifest.aspectRatio,
        orientation: manifest.orientation,
        rating: 5.0,
        description: manifest.editorial.tagline,
        image: manifest.coverImage,
        lore: manifest.editorial.lore,
        strategy: manifest.editorial.mechanics,
        tips: manifest.editorial.tips,
        keyboardControls: manifest.keyboardControls,
        gamepadControls: manifest.gamepadControls,
        touchControls: manifest.touchControls,
        tags: manifest.tags,
        screenshots: manifest.screenshots,
        developer: manifest.developer,
        releaseDate: manifest.releaseDate,
        platform: 'WebGPU / WebGL2 (WASM)',
      },
    },
  ])
);
