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
    "releaseDate": "2026-12-04",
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
      "wasmVersion": "0.9.0",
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
      "tagline": "Monsoon wet-asphalt 3D drift time-trial powered by Rust, WebAssembly & WebGPU. Chase holographic ghosts at 60 FPS.",
      "lore": "THE KURO-VESPER RIFT — SECTOR 09 MONSOON CORRIDOR\n\nCarved three hundred meters beneath the coastal cloud deck of Neo-Kagoshima, the Kuro-Vesper Rift was originally engineered in 2071 as a pressurized subterranean geothermal freight artery. Massive basalt retaining walls were laser-scored to channel monsoon runoff into hydroelectric turbines, while elevated titanium gantries carried mag-lev optical telemetry trunks between coastal server arcologies. When automated drone freight migrated to upper-altitude orbital tubes, the 1.8-kilometer closed basalt loop was left abandoned to permanent coastal mist, standing rain pools, and the hum of leftover grid relays.\n\nThat silence lasted less than six months. Underground chassis engineers from the Pacific Drift Syndicate discovered that the rift's rain-glazed volcanic asphalt created a razor-thin friction envelope unlike any dry track on Earth. Standing puddles drop surface roughness to near-mirror smoothness while adjacent dry tire grooves bite hard enough to snap a chassis back into line. Combined with eight-degree natural banking and twelve still-active optical timing gantries along the canyon floor, Sector 09 became the ultimate proving ground for human precision against predictive telemetry ghosts.\n\nTHE VX-09 OBSIDIAN VIPER\n\nEvery pilot entering Cyber-Canyon Drift commands the VX-09 Obsidian Viper — a custom widebody electric-turbine drift prototype designed specifically for high-slip wet-asphalt time trials. Rather than relying on heavy mechanical differentials, the VX-09 pairs dual independent rear hub-turbines with a matte-obsidian titanium monocoque and a high-downforce swan-neck GT wing.\n\nDuring normal grip driving, torque vectoring keeps the Viper planted at speeds up to 265 km/h. The instant a pilot initiates a drift, rear slip controllers deliberately release lateral bite, swinging the tail between twenty and forty-five degrees while channeling regenerative kinetic energy directly into the twin plasma Nitro Overdrive capacitors. Those cyan and crimson lightbars aren't merely cosmetic: left cyan rails mark outer braking lines while right crimson barriers signal tightening cliffside walls through thick canyon mist.\n\nTHE HOLOGRAPHIC GHOST LEAGUE\n\nIn the Kuro-Vesper Rift, there is no rubber-banding AI and no traffic clutter. Every competitive run pits you head-to-head against a live translucent Fresnel hologram projected directly onto the wet highway ahead of your hood. On your maiden run, you chase the Studio Par Ghost — a clean 64-second benchmark pace carved by Spielcade's test drivers. The moment you cross Lap 2 and establish a verified Personal Best, your own telemetry line is quantized and synced to your Spielcade cloud slot, letting you race your own best drift angles millimeter-for-millimeter on every future session.\n\nBUILT NATIVE IN RUST, WEBASSEMBLY & WEBGPU\n\nCyber-Canyon Drift is the flagship title of Spielcade 2.0's exclusive 3D architecture. Rather than wrapping a heavy JavaScript scene graph on the browser's main thread, the entire physically based rendering pipeline, fixed 60 Hz vehicle simulation, procedural rain-puddle shader, and holographic ghost engine are compiled from lean Rust and wgpu into a sub-150 KB Brotli WebAssembly binary. Rendering executes inside an isolated OffscreenCanvas Web Worker for locked 60 FPS frame pacing with zero main-thread stutter, paired with a zero-download procedural WebAudio turbine soundscape that reacts instantaneously to RPM, wet-tire slip, and Nitro Overdrive.",
      "mechanics": "SLIP-ANGLE DRIFT PHYSICS & MULTIPLIER ECONOMY\n\nCyber-Canyon Drift uses a decoupled velocity-versus-heading simulation running at a deterministic 60 Hz fixed timestep. Your total competitive score combines four tightly linked pillars: banked drift chains, high-speed pace points, apex boost pads, and your Lap 2 finish time plus clean-run bonus.\n\nHolding W (or Right Trigger on a gamepad) delivers punchy low-end launch torque from 0 to 100 km/h in under two seconds and climbs to a 266 km/h natural cruise ceiling. Pressing Space above 85 km/h while steering initiates a controlled rear breakaway. Unlike stiff rail-drifters, the VX-09 preserves real world-space momentum: counter-steering mid-slide widens your arc smoothly, while leaning back into the turn deepens your slip angle up to 45 degrees.\n\nEvery tenth of a second you hold an unbroken slip angle above 9 degrees builds your live Unbanked Drift Pool and climbs your Drift Multiplier from 1.0x up to 4.0x. Simultaneously, sustained drifts rapidly charge your Nitro Overdrive meter. Straightening the nose cleanly banks the entire amplified pool permanently into your verified score. Slamming hard into a neon cliffside guardrail, however, shatters 75% of any unbanked drift chain and resets your multiplier to 1.0x — rewarding composure and surgical exit control over reckless wall-riding.\n\nNITRO OVERDRIVE & APEX BOOST PADS\n\nTapping Left Shift (or Gamepad B / RB) ignites Nitro Overdrive, surging top speed up to 348 km/h, widening chase-camera FOV dynamically, and saturating the wet asphalt with twin plasma exhaust reflections. The golden rule of top-10 leaderboard runs is simple: never burn Nitro mid-corner. Drift cleanly through the sweeping basalt bends to fill your tank, straighten out at the corner exit, and fire Nitro right across the six glowing razor-lime Apex Boost Pads embedded on the highway. Each boost pad grants an instant +24% Nitro recharge, a +55 km/h velocity kick, and +350 bonus points.\n\nSECTOR-BY-SECTOR CIRCUIT BREAKDOWN (2 LAPS, 24 GATES)\n\nSectors 1 through 3 (The Monsoon Descent): Launch straight through the glowing razor-lime Start/Finish gantry and carry full throttle into the first sweeping downhill left-hander. Clip the inside cyan curb before Sector 2, hold a 25-degree drift through the standing rain pools, and exit straight onto Boost Pad 1.\n\nSectors 4 through 6 (Obsidian Hairpin & Twin S-Chicane): This technical middle valley is where massive 4.0x drift multipliers are forged. Tap S briefly before Sector 4 to pitch weight forward, whip the rear with Space, and link the left-to-right transition seamlessly without touching the crimson outer rail.\n\nSectors 7 through 9 (Basalt Overpass S-Curves): The road elevates twenty meters above the lower rift floor with gentle eight-degree corner banking. Stay aggressive on throttle — the natural banking lets you carry 240+ km/h sideways while charging a full 100% Nitro tank.\n\nSectors 10 through 12 (Viaduct Straight & Final Corkscrew): Hit Boost Pad 5 exiting Sector 9, unleash full Nitro Overdrive down the rain-slicked viaduct past towering skyline monoliths, and carve one final controlled drift through Sector 11 to cross the Start/Finish arch with maximum speed and time bonus.\n\nCAMERA MODES & CRYPTOGRAPHIC LEADERBOARD INTEGRITY\n\nPress C at any time during a run to cycle between Dynamic Chase Cam, Low Cinematic Drift Cam (dramatizing wet-asphalt reflections and sparks), and ultra-responsive Hood Bumper Cam preferred by top time-trial specialists. Press R for zero-latency run resets that immediately allocate a fresh server-signed run seed.\n\nWhen you cross Checkpoint 24 at the end of Lap 2, the Rust WebAssembly runtime computes a deterministic telemetry digest inside WASM memory from your server-issued seed, final score, elapsed milliseconds, and monotonic checkpoint count. Spielcade's edge verification API validates your HMAC-SHA256 session token and telemetry bounds before committing your score to the Realtime Global Arena alongside your verified badge and XP reward.",
      "tips": [
        "Initiate drifts early before apex entry with Space to build a 4.0x multiplier while recharging Nitro Overdrive.",
        "Straighten your nose cleanly after each corner to bank your unbanked drift chain before risking a high-speed barrier scrape.",
        "Save Nitro Overdrive for straight exits and chain it directly across the 6 glowing razor-lime Apex Boost Pads.",
        "Press C (or click the camera pill) to switch between Chase, Wide Drift, Hood, and road-hugging Bumper Cam — crossing the finish line triggers a 360-degree Orbit showcase.",
        "Hit R anytime after a mistake for a zero-latency reset against your translucent holographic Ghost Rival."
      ],
      "changelog": [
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
