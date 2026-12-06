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
    "title": "Dhaka Horizon",
    "category": "Open-World Sandbox",
    "status": "active",
    "developer": "Spielcade Studio",
    "releaseDate": "2026-12-06",
    "aspectRatio": "16:9",
    "orientation": "landscape",
    "coverImage": "/games/cyber-canyon-drift/cover.webp",
    "screenshots": [
      "/games/cyber-canyon-drift/cover.webp"
    ],
    "tags": [
      "Open-World",
      "Sandbox",
      "Dhaka",
      "3D Driving",
      "WebGPU",
      "Rust",
      "60FPS"
    ],
    "keyboardControls": {
      "W / ↑": "Accelerate",
      "S / ↓": "Brake / Reverse",
      "A / D or ← / →": "Precision Steer",
      "Space": "Handbrake / Drift (Car) • Jump (On Foot)",
      "Shift": "Nitro Overdrive (Car) • Sprint (On Foot)",
      "C": "Switch Camera (Chase / Wide / Hood / Cockpit / Drone • Shoulder / Orbit)",
      "F / E": "Enter / Exit Vehicle • Interact (Pan Stall, Food Cart & Bench)",
      "I": "Toggle Engine Ignition (Lights & Exhaust)",
      "Mouse Drag / Q / G": "360° Cinema Camera Look & Orbit",
      "L": "Cycle Time of Day (Golden Hour / Neon Night / Noon)",
      "Tab / N": "Tune Dhaka FM Radio",
      "R": "Respawn at Central Crossroad",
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
      "wasmVersion": "3.15.0",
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
      "tagline": "Mini-GTA 6 Dhaka open-world sandbox powered by Spielcade Engine v3.0 — infinite 2/3/4-way Dhaka avenues, live districts, 120 Hz Rapier3D physics & WebGPU.",
      "lore": "THE KURO-VESPER RIFT — SECTOR 09 MONSOON CORRIDOR\n\nCarved three hundred meters beneath the coastal cloud deck of Neo-Kagoshima, the Kuro-Vesper Rift was originally engineered in 2071 as a pressurized subterranean geothermal freight artery. Massive basalt retaining walls were laser-scored to channel monsoon runoff into hydroelectric turbines, while elevated titanium gantries carried mag-lev optical telemetry trunks between coastal server arcologies. When automated drone freight migrated to upper-altitude orbital tubes, the 1.8-kilometer closed basalt loop was left abandoned to permanent coastal mist, standing rain pools, and the hum of leftover grid relays.\n\nThat silence lasted less than six months. Underground chassis engineers from the Pacific Drift Syndicate discovered that the rift's rain-glazed volcanic asphalt created a razor-thin friction envelope unlike any dry track on Earth. Standing puddles drop surface roughness to near-mirror smoothness while adjacent dry tire grooves bite hard enough to snap a chassis back into line. Combined with eight-degree natural banking and twelve still-active optical timing gantries along the canyon floor, Sector 09 became the ultimate proving ground for human precision against predictive telemetry ghosts.\n\nTHE VX-09 OBSIDIAN VIPER\n\nEvery pilot entering Cyber-Canyon Drift commands the VX-09 Obsidian Viper — a custom widebody electric-turbine drift prototype designed specifically for high-slip wet-asphalt time trials. Rather than relying on heavy mechanical differentials, the VX-09 pairs dual independent rear hub-turbines with a matte-obsidian titanium monocoque and a high-downforce swan-neck GT wing.\n\nDuring normal grip driving, torque vectoring keeps the Viper planted at speeds up to 265 km/h. The instant a pilot initiates a drift, rear slip controllers deliberately release lateral bite, swinging the tail between twenty and forty-five degrees while channeling regenerative kinetic energy directly into the twin plasma Nitro Overdrive capacitors. Those cyan and crimson lightbars aren't merely cosmetic: left cyan rails mark outer braking lines while right crimson barriers signal tightening cliffside walls through thick canyon mist.\n\nTHE HOLOGRAPHIC GHOST LEAGUE\n\nIn the Kuro-Vesper Rift, there is no rubber-banding AI and no traffic clutter. Every competitive run pits you head-to-head against a live translucent Fresnel hologram projected directly onto the wet highway ahead of your hood. On your maiden run, you chase the Studio Par Ghost — a clean 64-second benchmark pace carved by Spielcade's test drivers. The moment you cross Lap 2 and establish a verified Personal Best, your own telemetry line is quantized and synced to your Spielcade cloud slot, letting you race your own best drift angles millimeter-for-millimeter on every future session.\n\nBUILT NATIVE IN RUST, WEBASSEMBLY & WEBGPU\n\nCyber-Canyon Drift is the flagship title of Spielcade 2.0's exclusive 3D architecture. Rather than wrapping a heavy JavaScript scene graph on the browser's main thread, the entire physically based rendering pipeline, deterministic 120 Hz Rapier3D vehicle simulation, 2-cascade PCF directional shadow atlas, Split-Sum PBR IBL, and holographic ghost engine are compiled from lean Rust and wgpu into a compact Brotli WebAssembly binary. Rendering executes inside an isolated OffscreenCanvas Web Worker for locked 60 FPS frame pacing with zero main-thread stutter, paired with a zero-download WebAudio v2 engine synthesis soundscape that reacts instantaneously to RPM, wet-tire slip, turbo blow-off, and Nitro Overdrive.\n\n3D ASSETS & PBR ATTRIBUTION\n\nBase supercar bodywork adapted from \"CarConcept\" (Khronos glTF-Sample-Assets, © Eric Chadwick / Darmstadt Graphics Group, licensed under CC-BY 4.0 — re-conditioned in Blender 5.3 for Spielcade's articulated 9-slot SceneGraph with custom active GT aero wing). Photographed environment PBR materials (\"asphalt_track\", \"cliff_side\", \"leafy_grass\", \"brushed_concrete_04\", \"metal_plate_02\") sourced from Poly Haven (CC0 Public Domain).",
      "mechanics": "120 HZ RAPIER3D SUSPENSION & PACEJKA SIMCADE DRIFT PHYSICS\n\nCyber-Canyon Drift v1.0 runs on Spielcade Engine v2.0's deterministic 120 Hz Rapier3D rigid-body vehicle simulation (two physics substeps per 60 Hz render frame). The VX-09 Obsidian Viper Mk.II rides on four independent raycast spring-damper wheel assemblies with asymmetric bump and rebound damping, front and rear anti-roll bars, forward brake-dive and throttle-squat weight transfer, Pacejka Magic Formula combined-slip tires, and a 6-speed automatic gearbox.\n\nHolding W (or Right Trigger on a gamepad) delivers punchy launch torque across all six gears up to 274 km/h natural cruise speed while illuminating the live RPM tachometer and 2-Axis G-Force meter. Pressing Space above 65 km/h initiates controlled rear slip: subtle counter-steer stability assist keeps wide 35–45 degree drifts thrilling on keyboards, gamepads, and touch controls while preserving authentic momentum. Under heavy braking, the articulated Active GT Rear Wing pitches +26 degrees into high-downforce Airbrake mode as all four carbon-ceramic brake rotors glow incandescent orange-red and lay persistent 3D vulcanized rubber skidmarks across the wet tarmac.\n\nDRIFT MULTIPLIER ECONOMY, NITRO OVERDRIVE & SURFACE PHYSICS\n\nHolding an unbroken slip angle above 9 degrees builds your Unbanked Drift Pool, climbs your Drift Multiplier from 1.0x up to 4.0x, fills your Nitro Overdrive capacitor, and erupts thick volumetric drift smoke from the rear tires. Straightening the nose cleanly banks the amplified chain permanently into your score, while slamming hard into steel canyon guardrails triggers contact-manifold sparks and shatters 70% of unbanked drift points.\n\nEvery triangle of the 1.68 km highway carries a physical surface material tag: raised 3D Apex Curbs send rhythmic suspension vibration and rumble audio through the chassis, while Standing Rain Puddles lower tire grip and kick up dense rooster-tail spray plumes. Tap Left Shift (or Gamepad B / RB) on straight exits to flatten the Active GT Rear Wing into low-drag DRS mode, unleash twin plasma exhaust flames up to 351 km/h, and chain across the six glowing razor-lime Apex Boost Pads (+24% Nitro, real 3D forward impulse, +350 bonus points). Clipping any of the 24 knockable dynamic trackside safety bollards sends them tumbling across the circuit for a +75 style bonus.\n\nCIRCUIT LANDMARKS & SECTOR-BY-SECTOR RACING LINE (2 LAPS, 24 GATES)\n\nCarve two full laps (24 monotonic checkpoint gates) through 16 frustum-culled canyon sectors featuring sweeping 8-degree banked volcanic basalt bends lined with 72 reflective hairpin chevron signs, a 155-meter illuminated ribbed concrete canyon tunnel bathed in overhead LED lighting, and a dramatic 195-meter open-gorge cable-stayed suspension bridge suspended beneath four 44-meter concrete A-frame pylons.\n\nSectors 1 through 3 (The Monsoon Descent): Launch cleanly off the start grid in 1st gear, hold full throttle through the first sweeping downhill left-hander, and clip the inside apex rumble curb to set up a smooth 25-degree slide across Boost Pad 1.\n\nSectors 4 through 6 (Concrete Canyon Tunnel & Hairpin Entry): Brake briefly before entering the 155-meter illuminated concrete tunnel to pitch weight onto the front axle and deploy the Active Airbrake Wing, then whip the tail cleanly under the strobing overhead LED strips without grazing the outer barrier.\n\nSectors 7 through 9 (Cable-Stayed Suspension Bridge Gorge): As the volcanic canyon walls drop away into the misty twilight chasm, unleash Nitro Overdrive across the 195-meter cable-stayed bridge deck beneath four towering 44-meter pylons while dodging knockable apex bollards for bonus points.\n\nSectors 10 through 12 (Viaduct Straight & Final Corkscrew): Chain Boost Pads 5 and 6 down the rain-slicked viaduct, link one final controlled 4.0x drift through Sector 11, and straighten the nose before Checkpoint 24 to bank your full multiplier and capture the maximum time bonus.\n\n4-MODE MOTORSPORT CAMERAS & CRYPTOGRAPHIC VERIFICATION\n\nPress C (or click the camera badge in the control deck) anytime to cycle between Dynamic Chase, Wide Drift, Hood, and road-hugging Bumper Cam. Crossing Checkpoint 24 automatically triggers a 360-degree cinematic Orbit Finish showcase while WebAssembly computes your deterministic telemetry digest for HMAC-SHA256 server verification on the Realtime Global Arena.",
      "tips": [
        "Drive across infinite 128m × 128m procedural Dhaka chunks with 2-way, T-junction, and 4-way arterial avenues, beveled black-and-white curbs, and zebra crosswalks.",
        "Press C anytime to switch between Chase Cam, Wide Cruiser Cam, and elevated Drone Cam to survey Dhaka's buildings, Krishnachura trees, and intersections.",
        "Press Tab or N to tune through Dhaka FM radio stations and press I to toggle vehicle engine ignition.",
        "Hold Space to kick out the rear axle around wide Dhaka crossroads and tap Shift for Nitro Overdrive while recharging on every drift.",
        "Hit R anytime for an instant respawn at the central Gulshan/Dhaka crossroad with zero reload latency."
      ],
      "changelog": [
        {
          "version": "3.15.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W6 Exit Gate — Visual Polish, Sky-Harmonized Biome Atmosphere & Strict 60 FPS Performance Lock (Pre-Day 18 Ready!).",
            "Unified `park_ground_batch` and `urban_ground_batch` into a single `terrain_ground_batch` (`Mode 18.0`, `-1` draw call & `-1` GPU material) rendering both natural grass/earth/sand/jungle/hillside terrain and matte weathered Dhaka plaza/bazaar courtyard paving with zero green tint bleed.",
            "Harmonized `pbr_shader.wgsl` atmospheric perspective fog 1:1 with Photorealistic Sky v3.5 horizon colors across Noon, Golden Hour & Night, paired with smooth biome-aware fog density transitions (`0.00115` clear Bay Sea, `0.00130` open Fields/Village, `0.00152` Dhaka Metro/Market, `0.00180` misty Sylhet Mountain Hills, `0.00205` humid Lawachara Jungle).",
            "Enforced automated W6 8-Biome Exit Gate across all 8 regions: strictly `<= 60` main-pass draw calls, `<= 28%` CSM shadow caster ratio (`48m` traffic & `34m` crowd shadow partitioning), `80` live 9-type road vehicles, `168` living 4-archetype × 16-color citizens, `153` wing-flapping sky birds, and lean dual-backend WASM (`<= 480 KB` WebGPU / `<= 960 KB` WebGL2 Brotli)."
          ]
        },
        {
          "version": "3.14.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W5 — Living Random People & Biome Crowds (168 Animated Bangladeshi Citizens Across Footpaths, Crosswalks, Markets, Villages, Fields & Beaches!).",
            "Sculpted & EEVEE-audited `dhaka_citizens.glb` (`284.9 KB`, 0 glTF warnings) + 1024px PBR atlas in Blender 5.3 featuring 4 authentic Bangladeshi archetypes: `Citizen_Urban_Walker` (collared shirt, trousers & leather satchel), `Citizen_Traditional_Local` (flowing Jamdani silk Sari w/ golden Zari hem, diagonal pallu & hair bun), `Citizen_Market_Vendor` (long Khadi Panjabi, checkered plaid Lungi & shoulder Gamcha), and `Citizen_Field_Youth` (sport tee, denim & backpack).",
            "Engineered `Mode 17.0` Zero-CPU GPU Procedural Citizen Walk, Arm Counter-Swing & Idle Breathing in `pbr_shader.wgsl` with Selective UV-Row Clothing Tinting across 16 authentic Bangladeshi garment colors (zero skin tinting, un-tinted Gold Zari & Gamcha) rendering 168 live citizens in just 4 GPU-instanced draw calls.",
            "Built `CrowdManager` (`spielcade-world::crowd`) driving 168 forward-biased citizens strolling raised Dhaka footpaths, crossing zebra crosswalks, browsing Haat Markets & Pan stalls, walking rural villages & green fields, strolling golden Bay Sea beaches, and politely sidestepping oncoming cars."
          ]
        },
        {
          "version": "3.13.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W4 — Expanded High-Density Dhaka Vehicle Fleet (9 Authentic Vehicle Archetypes w/ Sculpted Drivers & Riders + 80 Live Biome-Aware Forward-Biased Road Vehicles!).",
            "Upgraded `dhaka_vehicles.glb` (`900.9 KB`, 0 glTF warnings) + 1024px PBR atlas in Blender 5.3: added sculpted Bangladeshi Rickshaw Puller (plaid lungi & crimson gamcha), seated Dhaka CNG Driver, and open-window Bus Cab Driver alongside 3 brand-new detailed road vehicles — `Vehicle_Bicycle` (crimson commuter cycle + pedaling cyclist), `Vehicle_Motorbike` (150cc Dhaka street motorcycle + helmeted rider), and `Vehicle_Microbus` (iconic Bangladeshi HiAce highway van with roof luggage rack & stripes).",
            "Scaled `TrafficManager` from 48 -> 80 live autonomous road vehicles with 70% Forward-Sightline Spawning Priority (`24m–168m` ahead of travel direction) and Biome-Authentic traffic distributions across all 8 regions (dense CNG/Rickshaw/Bus/Motorbike in Town & Market, Bicycles/Rickshaws/Microbuses in Villages & Fields, Tourist Microbuses/Coaches/Motorbikes along Bay Sea & Mountain highways)."
          ]
        },
        {
          "version": "3.12.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W3 — High-Detail Anti-Repetition Architecture Pack (8 Brand-New Blender 5.3 Buildings for Town, Market, Village, Fields & Bay Sea).",
            "Sculpted & EEVEE-audited `dhaka_world_buildings.glb` (`225.6 KB`, 0 warnings) + 1024px architectural PBR atlas featuring: `Town_Glass_Skyscraper`, `Town_Terrace_Midrise`, `Market_Haat_Arcade` (colorful striped bazaar awnings & produce crates), `Heritage_Mosque_Landmark` (emerald onion domes & twin minarets), `Village_Tin_Bari` (corrugated Dheu Tin homestead), `Village_Bamboo_Cottage` (Chatai bamboo + thatched roof + conical haystack), `Field_Farmhouse_Barn`, and `Beach_Resort_Cabana` (elevated stilt resort & lifeguard watchtower).",
            "Upgraded `chunk.rs` with 14 authentic Bangladesh facade palettes, zero-adjacent-duplicate lot selection, deep rear-lot urban infill, countryside field farmhouses & haystacks, organic ±15° rotated rural village clusters, and skyscraper horizon skylines."
          ]
        },
        {
          "version": "3.11.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W2 — Photorealistic Sky v3.5, High-Detail Blender 5.3 Organic Nature, 3D Sylhet/Chittagong Mountains, Jungle Flora & 150+ Sculpted Wing-Flapping Sky Birds.",
            "Upgraded `sky_shader.wgsl` to Photorealistic Sky v3.5: Rayleigh azure zenith + golden-hour Mie scattering, 5-octave domain-warped 3D sunlit cumulus clouds with directional sun self-shadowing & silver lining, high-altitude wispy cirrus streaks, crisp solar corona & twinkling starfield.",
            "Sculpted & EEVEE-audited `dhaka_nature_hd.glb` (`800.3 KB`, 0 warnings) + 1024px botanical/geological PBR atlas featuring 9 HD organic assets: multi-branched Mango/Banyan, Krishnachura umbrella, 15-frond Coconut Palm, 17.5m Jungle Canopy giant, feathery Bamboo Grove, Banana & Shrub cluster, sculpted 3D twin-peak Mountain Range (`Mode 8.0` grass-to-granite blending), Bangladeshi wooden Nouka fishing boat + striped beach umbrella, and aerodynamic M-arch Birds.",
            "Wired Zero-CPU GPU Vertex Wing-Flapping (`Mode 15.0` in `pbr_shader.wgsl`) with natural flap-and-soar cadence across 153 live banking sky birds (White Coastal Seagulls over Bay Sea, Highland Eagles over Mountains, Dhaka Black Kites & Egrets over Town/Fields)."
          ]
        },
        {
          "version": "3.10.0",
          "date": "2026-12-06",
          "notes": [
            "World Expansion Milestone W1 — 60 FPS Performance Recovery, 8 Seamless Regional Biomes, Biome-Aware Roads, Animated Bay of Bengal Sea & Live Phase-Synced Traffic Signals.",
            "60 FPS Performance Recovery Pass: eliminated redundant per-substep GPU uploads via single-pass `sync_visuals()`, culled invisible daytime Forward+ streetlamp/headlight loops, tightened 2-Cascade CSM shadow atlas to `1536x768`, tuned `FramePacer` dynamic resolution (`0.62–1.0`), and capped HiDPI backing buffer to crisp `1600x900` HD.",
            "Expanded world map into 8 seamless Bangladesh-inspired biomes (`DHAKA METRO TOWN`, `OLD DHAKA MARKET`, `GARDEN SUBURB`, `GREEN FIELDS & PARK`, `BANGLADESH VILLAGE`, `BAY SEA & BEACH`, `SYLHET MOUNTAIN HILLS`, `LAWACHARA JUNGLE`) with matte dry multi-biome ground (`Mode 18.0`), zero-adjacent-duplicate lot variety & 10-color facade palettes.",
            "Added Animated Shimmering Ocean Sea & Rolling White Shoreline Surf Foam (`Mode 16.0`) along Coastal Sea beaches, biome-aware earthy/grassy country road verges & sandstone coastal promenades (`Mode 13.0`), 72% Ring-0 forward-biased traffic spawning, and live single-bulb Red/Yellow/Green traffic signal phase lighting (`Mode 10.0`)."
          ]
        },
        {
          "version": "3.9.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 3, Day 17 — Rule-Obeying Autonomous Dhaka Traffic AI (48 Live Driving Vehicles, IDM Car-Following & 2/3/4-Way Traffic Signals).",
            "Built `TrafficManager` (`spielcade-world::traffic`) driving 48 autonomous CNG Auto-Rickshaws, Cycle Rickshaws, Dhaka City Buses, multi-color City Sedans, Compact Hatchbacks & DMP Metro Police Patrol SUVs smoothly along Bangladesh left-hand `RoadGraph` lane splines with seamless chunk-to-chunk handoffs & distance recycling.",
            "Implemented Intelligent Driver Model (`idm_acceleration`) longitudinal car-following, live Red/Yellow/Green intersection signal stop-line halting, cross-traffic box yielding, and polite braking for the player's supercar or walking protagonist.",
            "Merged all 48 moving traffic vehicles into the existing 6 GPU-instanced vehicle batches with 55m CSM shadow partitioning (`0` extra draw calls!) plus crisp elastic bumper impulse response on player-vs-NPC contact."
          ]
        },
        {
          "version": "3.8.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 3, Day 16 — Blender 5.3 High-Detail Dhaka Vehicle Fleet (`dhaka_vehicles.glb` + 1024px Dhaka Vehicle PBR Atlas) & Live Roadside Street Scenery.",
            "Sculpted & EEVEE-audited 6 iconic Bangladeshi vehicles + 6 `_COL` physics colliders (`792.6 KB`, 0 warnings): emerald-green Dhaka CNG Auto-Rickshaw with black steel passenger safety cage & single central headlamp, hand-painted UNESCO Dhaka Cycle Rickshaw with pleated sun-hood & spoked wheels, Dhaka City Transit Bus with red/cream/green livery & glowing amber LED route board, Dhaka Metropolitan Police (`DMP`) Patrol SUV with steel bullbar & HDR red/blue roof lightbar, and tintable City Sedan & Compact Hatchback.",
            "Populated Ring-0 Dhaka avenues, bus stop shelters, Police Thanas, and corner stands with grounded, shadow-partitioned, single-source collided roadside vehicles (multi-color Sedans/Hatchbacks, CNG & Rickshaw stands, Bus Stop coaches, and DMP Patrol SUVs) ready for Day 17 autonomous Traffic AI!"
          ]
        },
        {
          "version": "3.7.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 2, Day 15 Exit Gate — Dhaka Roadside Street-Life Interactions, Bench Resting & Stamina Energy System.",
            "Added ECS proximity interaction triggers (`spielcade-world::interact`) across Ring-0 Dhaka footpaths: order hot Tong Cha & Misti Pan (`Press E — Order Cha & Pan ৳20`), grab spicy Dhaka Fuchka & Chotpoti (`Press E — Order Fuchka & Chotpoti ৳30`), admire Roadside Playground football/cricket fields (`Press E — Watch Dhaka Maidan Field`), and re-enter your parked VX-09 supercar seamlessly (`Press F`).",
            "Added `PlayerMode::Sitting` with a relaxed 5-limb seated protagonist pose on Dhaka wooden park benches (`Press E — Rest on Bench`, `Press E` or move `WASD` to stand back up) with rapid Energy recovery and unobstructed 360-degree camera orbit.",
            "Added live On-Foot `ENERGY` / `RESTING` stamina bar in `WasmGameHost` (`Shift` sprint drains energy; benches, Cha & Fuchka restore it to 100%) and warm Rhodes harmonic street-life chimes in `SpielcadeSynthAudio`."
          ]
        },
        {
          "version": "3.6.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 2, Day 14 — Seamless Dual-Mode Cinema Camera Rig (`CinemaCameraRig` + Rapier3D Wall Collision Pull-In).",
            "Built a unified dual-mode camera controller (`spielcade-world::camera`) covering 5 driving views (`CHASE`, `WIDE`, `HOOD`, `COCKPIT`, `DRONE`) and 2 GTA-style on-foot third-person orbit views (`SHOULDER`, `ORBIT`) with silky cubic ease-in-out transitions whenever stepping out of or climbing into your VX-09 supercar.",
            "Added 360-degree mouse-drag / pointer-lock mouse-look & vertical pitch clamping (`-24°` to `+48°`) in `WasmGameHost` alongside `Q`/`G` keyboard orbit and twin-stick gamepad right-stick orbit, plus smooth GTA-style free-look auto-recentering when cruising forward.",
            "Added Rapier3D sphere-cast `resolve_camera_collision()` in `spielcade-physics` with dual-speed boom spring recovery (instant pull-in on Dhaka building walls & footpath clearance, smooth cinematic extend when clear) plus dynamic speed/sprint/Nitro FOV kick."
          ]
        },
        {
          "version": "3.5.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 2, Day 13 — Blender 5.3 Articulated Third-Person Dhaka Protagonist (`dhaka_protagonist.glb`) & Rapier3D `KinematicCharacterController`.",
            "Sculpted a 6-node articulated Dhaka urban protagonist in Blender 5.3 (`Player_Torso_Head`, `Player_Arm_L`, `Player_Arm_R`, `Player_Leg_L`, `Player_Leg_R`, `Player_Capsule_COL`) wearing the matching teal-navy bomber jacket, crimson zipper trim, cream tee, leather crossbody sling pack, glowing cyan smartwatch, dark denim joggers, aviator sunglasses, and white/crimson sneakers — sharing the 1024px `dhaka_cockpit` PBR atlas (`0 KB` extra VRAM!).",
            "Built a dedicated Rapier3D `CharacterControllerRig` (`spielcade-physics::character`) with a `1.76m × 0.66m` capsule, automatic `+0.16m` Dhaka footpath curb & stair step-climbing (`CharacterAutostep`), curb step-down snap-to-ground, smooth diagonal building/vehicle wall sliding, and responsive `Space` jumping + gravity.",
            "Added hierarchical forward-kinematics locomotion animation in `dhaka-horizon` (opposite-phase walk/sprint leg & arm swings, athletic forward sprint lean, shoulder counter-twist, idle breathing, airborne jump pose, and silky step-up vertical damping)."
          ]
        },
        {
          "version": "3.4.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 2, Day 12 — Engine Ignition (`I`) & Enter/Exit Vehicle State Machine (`F` / `E`).",
            "Implemented full 4-state `PlayerMode` transitions (`Driving ↔ ExitingVehicle ↔ OnFoot ↔ EnteringVehicle`): press `I` to cut ignition (extinguishing headlights/taillights, silencing exhaust audio & holding parking brake), or stop below 12 km/h and press `F`/`E` to smoothly step out onto Dhaka's footpaths.",
            "Added Rapier3D zero-wall-clip `find_safe_vehicle_exit()` physics probing (prioritizing Right-Hand-Drive driver door, auto-falling back to passenger side if parked flush against a building wall, and grounding feet cleanly onto `+0.16m` raised footpaths or park grass).",
            "Added on-foot Dhaka roaming (`WASD` walk, `Shift` sprint, `Q`/`G` camera orbit), live GTA-style context action prompt pills (`Press F — Enter VX-09 Supercar`), and unlocked `KeyF` cleanly for open-world gameplay in `WasmGameHost`."
          ]
        },
        {
          "version": "3.3.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 2, Day 11 — Visible Supercar Cockpit Interior, Articulated Steering Wheel & Seated Dhaka Driver (`dhaka_cockpit.glb`).",
            "Built a millimeter-fitted Blender 5.3 Right-Hand-Drive Dhaka supercar interior (`Car_Interior_Cockpit`) with crimson-stitched FIA GT bucket seats, Alcantara dashboard, glowing digital tachometer binnacle, center console Dhaka GPS map screen, push-start button, aluminum pedals & rearview mirror.",
            "Added an articulated flat-bottom GT carbon `Steering_Wheel` with glowing RPM shift LEDs & shift paddles, plus `Seated_Driver_Body` and `Seated_Driver_Hands` visibly gripping the wheel through crystal-clear alpha-blended Fresnel `Canopy_Glass` and turning live with `steer_rad`.",
            "Added First-Person `COCKPIT` driving camera mode (`C` cycles `CHASE → WIDE → COCKPIT → DRONE`) looking straight past the live rotating steering wheel, driver hands & glowing instrument gauges onto Dhaka's avenues."
          ]
        },
        {
          "version": "3.2.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 1, Day 10 Exit Gate — Dhaka Glowing Signage & Animated LED Billboard Shader (`Mode 10.0`) + 60 FPS City Drive Audit.",
            "Implemented `Mode 10.0` in `pbr_shader.wgsl`: automatic dusk-to-night HDR illumination ramp across Dhaka shopfronts, shopping malls, apartment windows (staggered per-room lighting), hanging Pan-stall bulbs, heritage Clock Tower faces, Bus Stop lightboxes, and animated LED billboard micro-scanlines with per-block Dhaka signage color variation.",
            "Added live Forward+ Dhaka Streetlamp Streaming: dynamically binds up to 7 nearest Ring-0 Boulevard Median LED lamps, Traffic Signal lamps, Pan-stall tungsten bulbs & Clock Tower plaza lights alongside dual car headlight spotlights (strictly `<= 10` total lights).",
            "Converted player car tires & forged rims to 2 GPU-instanced batches (`-6` draw calls), added real-time `last_draw_calls()` telemetry (`<= 45` draw-call budget verified across 49 infinite chunks), and added `L` hotkey to cycle 24-hour Dhaka lighting (Golden Hour -> Neon Night -> Dawn -> Noon) instantaneously."
          ]
        },
        {
          "version": "3.1.0",
          "date": "2026-12-06",
          "notes": [
            "Phase 1, Day 9 — Dhaka District Populator, Stride-3 Non-Repetitive Road Network & Blender 5.3 Roadside Parks & Landmarks Kit (`dhaka_parks.glb`).",
            "Eliminated straight-grid road repetition with a Stride-3 Organic Superblock Road Graph (8 curated GTA-style neighborhood topologies mixing 4-lane median-divided boulevards, winding 2-way corners, vista-terminating T-junctions & crossroads with 100% connectivity).",
            "Sculpted 8 brand-new high-detail Blender 5.3 assets in `dhaka_parks.glb` + 1024px PBR atlas: Football Goalposts with 3D rope nets, Dhaka Maidan Cricket Pitch with clay creases & 6 wooden stumps, Red-Brick & Iron Park Boundary Walls, Octagonal Terracotta Park Gazebo, Boulevard Median Planter Islands with marigold shrubs & twin LED lamps, Dhaka Concrete Power Utility Poles with transformers, Curved Blue Bus Stop Shelters, and the Heritage 4-Faced Dhaka Clock Tower.",
            "Upgraded `Tree_Krishnachura` (layered flame-red & fern canopy) and `Tree_Banyan` (authentic circular brick ghatla seating plinth), upgraded dry gritty bitumen asphalt shading, separated lush green park meadows from warm urban courtyards, and added Ring-0 Shadow-Instance Partitioning (`~78%` fewer shadow triangles) + smart 1.25 DPR cap for high FPS."
          ]
        },
        {
          "version": "3.0.0",
          "date": "2026-12-06",
          "notes": [
            "Unified Flagship Upgrade — Dhaka Horizon Mini-GTA 6 Open-World Sandbox on Spielcade Engine v3.0 (Days 1–8): consolidated directly into Spielcade's single flagship WebGPU game.",
            "Engine Foundation: hecs ECS open-world state (`spielcade-world`), 3-Ring 49-chunk 128m × 128m spatial streaming with zero-leak Ring-0 Rapier3D physics colliders, versioned Browser OPFS disk cache, alpha-blended Fresnel glass pipeline, GPU vertex wind sway, and 24-hour Dhaka sun/monsoon environment uniforms.",
            "Infinite Dhaka City & Road Network: 100% connected border-symmetric 2/3/4-way procedural road graph with left-hand drive lane splines, Dhaka avenue markings (Mode 12.0), beveled +0.16m black-and-white striped curbs & concrete footpaths (Mode 13.0), and live A* GPS pathfinding.",
            "Blender 5.3 Dhaka Modular Kits: real 3D Dhaka Apartments, Shopping Malls with translucent Fresnel glass atriums, Corner Shops, Police Thana, Pan & Tea Stalls, Street Food Carts, Overhead Billboards, Fluttering Roadside Banners, Park Benches, Traffic Signal Poles, and wind-swaying Krishnachura, Banyan & Palm trees (Mode 14.0), paired with the full 3D VX-09 Hypercar with 120 Hz Rapier3D suspension and dynamic LED headlights."
          ]
        },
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
