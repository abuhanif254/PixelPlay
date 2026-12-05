export interface BlogPost {
  slug: string;
  title: string;
  description: string;
  category: string;
  readTime: number;
  keywords: string[];
  author: {
    name: string;
    avatar?: string;
  };
  date: string;
  coverImage: string;
  content: string;
}

/**
 * Spielcade 2.0 Original Engineering Devlogs & Technical Deep-Dives.
 * Handcrafted first-party articles documenting our Rust + wgpu WebAssembly engine,
 * OffscreenCanvas architecture, HMAC anti-cheat verification, and flagship 3D games.
 */
export const blogRegistry: Record<string, BlogPost> = {
  'spielcade-engine-v2-rapier3d-csm-gltf-v1-launch': {
    slug: 'spielcade-engine-v2-rapier3d-csm-gltf-v1-launch',
    title: 'Spielcade Engine v2.0 & Cyber-Canyon Drift v1.0: Real Rapier3D Physics, Cascaded Shadows & glTF 2.0 in 339 KB',
    description:
      'Inside the production launch of Cyber-Canyon Drift v1.0 and our frozen Rust + WebGPU Engine v2.0 core: 120 Hz Rapier3D Pacejka physics, 2-cascade PCF shadows, Split-Sum PBR IBL, zero-bloat glTF 2.0, GPU instancing, and locked 60 FPS.',
    category: 'Engine Engineering',
    readTime: 9,
    keywords: [
      'Spielcade Engine v2.0',
      'Cyber-Canyon Drift v1.0',
      'Rapier3D WebAssembly',
      'WebGPU Cascaded Shadow Maps',
      'Split-Sum PBR IBL',
      'glTF 2.0 Rust wgpu',
    ],
    author: {
      name: 'MD Abu Hanif Mia',
      avatar: '/logo.png',
    },
    date: '2026-12-05T11:30:00Z',
    coverImage: '/games/cyber-canyon-drift/cover.webp',
    content: `
      <h2>From Early Prototype to Frozen Production Engine v2.0</h2>
      <p>When we shipped our first WebGPU vertical slice of <a href="/games/cyber-canyon-drift">Cyber-Canyon Drift</a>, procedural fragment shaders pushed integrated laptop GPUs down to 31 FPS while car handling still relied on a simplified 2D kinematic model. Today we are releasing <strong>Cyber-Canyon Drift v1.0.0</strong> alongside our frozen, reusable <strong>Spielcade Engine v2.0</strong> workspace — delivering true 6-DOF rigid-body physics, real-time cascaded shadows, Split-Sum image-based lighting, GPU-instanced glTF 2.0 architecture, and persistent 3D tire skidmarks at a locked <strong>60 FPS</strong> inside a <strong>339 KB</strong> Brotli-11 WebGPU binary.</p>

      <h2>1. Recovering Locked 60 FPS With Hardware-Mipmapped PBR Textures</h2>
      <p>Profiling revealed that evaluating multi-octave procedural noise inside the fragment shader for every wet-asphalt and basalt pixel was our #1 GPU bottleneck. In Milestone 1, we upgraded <code>PbrVertex</code> to a 56-byte MikkTSpace-compatible tangent layout, eliminated every per-pixel procedural noise loop from <code>pbr_shader.wgsl</code>, and built a zero-bloat texture streaming pipeline. Eighteen seamless 1024px and 512px WebP PBR maps (Albedo, Linear Tangent Normal, and opaque packed glTF 2.0 ORM totaling just 1.76 MB) decode off-main-thread inside our Dedicated Web Worker via native <code>createImageBitmap</code> and generate full hardware GPU mipmap chains on upload — adding zero image-decoder bytes to <code>game.wasm</code>.</p>

      <p>Combined with Early-Z skybox rejection (rendering the sky after opaque geometry at <code>z = 0.99999</code>), Quarter-Res Dual-Kawase HDR Bloom, FXAA 3.11 edge smoothing, and automatic <code>FramePacer</code> dynamic resolution scaling, integrated GPU frame times dropped from 32.2 ms straight down to locked 16.7 ms (60 FPS).</p>

      <h2>2. Deterministic 120 Hz Rapier3D &amp; 4-Wheel Pacejka Simcade Physics</h2>
      <p>Next, we built our reusable <code>spielcade-physics</code> crate on top of <code>rapier3d 0.22</code> compiled with <code>enhanced-determinism</code> at a fixed 120 Hz substep rate (two physics substeps per 60 Hz frame). The entire 1.68 km circuit compiles into a surface-tagged BVH trimesh distinguishing <code>WetAsphalt</code>, <code>StandingPuddle</code>, raised <code>ApexCurb</code> rumble strips, and low-friction <code>SteelGuardrail</code> walls, populated with 24 knockable 6-DOF dynamic safety bollards.</p>

      <p>Our <code>VehicleRig</code> simulates four independent raycast spring-damper wheel assemblies with asymmetric bump and rebound damping, front and rear anti-roll bars, forward brake-dive and throttle-squat weight transfer, Pacejka Magic Formula combined-slip tire curves, a 6-speed gearbox with live RPM torque curves, and a subtle Simcade Drift counter-steer stability assist layer. The result feels deeply physical and weighty while remaining immediately exhilarating on keyboard, gamepad, and mobile touch controls.</p>

      <h2>3. Real-Time 2-Cascade PCF Shadows, Split-Sum IBL &amp; 32-Light Forward+ Array</h2>
      <p>To ground the VX-09 Obsidian Viper and towering canyon architecture in physical light without exceeding WebGL2 downlevel bind-group caps, we added three lighting pillars inside <code>@group(3)</code>:</p>
      <ul>
        <li><strong>2-Cascade Directional Shadow Atlas:</strong> A 2048×1024 <code>Depth32Float</code> atlas snapped in world-origin light space to eliminate shadow swimming across Near (0–42 m) and Far (42–165 m) cascades, filtered with a branchless 4-tap rotated Poisson PCF kernel.</li>
        <li><strong>Startup GPU Split-Sum PBR IBL Baker:</strong> On boot, the GPU bakes a 32×32 diffuse irradiance cubemap, a 5-mip 128×128 GGX prefiltered specular cubemap, and a 128×128 2D BRDF integration LUT — delivering crisp clearcoat and rain-puddle reflections in real time.</li>
        <li><strong>32-Light Dynamic Forward+ Uniform Buffer:</strong> Packs dual 6-DOF car headlight spotlights (pitching live with Rapier3D suspension), reactive brake/drift/nitro glow, active checkpoint bounce, cantilevered highway streetlamps, and overhead concrete tunnel LED strips into a single 2,208-byte uniform buffer compatible with both WebGPU and WebGL2.</li>
      </ul>

      <h2>4. Zero-Bloat glTF 2.0 Scene Graph, GPU Instancing &amp; 16-Chunk World</h2>
      <p>Our new <code>spielcade-scene</code> crate parses full multi-node binary glTF 2.0 (<code>.glb</code>) scenes with zero external JSON parser bloat, propagates dirty-flagged parent-child <code>SceneGraph</code> transforms, extracts <code>_COL</code> physics collider nodes automatically, and performs 6-plane Gribb-Hartmann frustum culling across both the main camera and shadow cascades.</p>

      <p>Using GPU hardware instancing (<code>vs_instanced</code> and <code>vs_shadow_instanced</code>), 24 live dynamic Rapier3D safety bollards, 72 reflective hairpin chevron signs, 34 continuous ribbed concrete canyon tunnel arches (spanning a 155 m lit tunnel), and 4 towering 44 m cable-stayed suspension bridge pylons spanning a 195 m open canyon gorge render in just four single draw calls with full cascaded shadows. Meanwhile, the VX-09 hypercar articulates live through <code>SceneGraph</code> with a dynamic Active GT Rear Wing (+26° Airbrake under braking, −9° low-drag DRS on Nitro) and carbon-ceramic brake discs that heat to incandescent orange-red under heavy braking.</p>

      <h2>5. Tactile Finish: Persistent Skidmarks, Volumetric Smoke &amp; WebAudio v2</h2>
      <p>To unite physics, visuals, and sound into one unmistakable tactile feedback loop, v1.0 adds dedicated alpha-blended GPU decal (<code>fs_skidmark</code> with hardware polygon depth bias) and volumetric smoke (<code>fs_smoke</code>) pipelines. Up to 2,200 terrain-conforming skidmark quads lay persistent vulcanized rubber across dry/wet asphalt and hydroplane displacement wakes across puddles, accompanied by billowing volumetric tire drift smoke, four switchable camera rigs (Chase, Wide Drift, Hood, Bumper) plus automatic 360° Orbit Finish showcase, a live 2-Axis G-Force cockpit meter, and a 3-oscillator procedural WebAudio v2 synth with pressurized turbo blow-off valve and curb suspension thump.</p>

      <h2>Ready for Flagship Game #2</h2>
      <p>With <code>spielcade-abi</code>, <code>spielcade-physics</code>, <code>spielcade-scene</code>, and <code>spielcade-engine</code> now frozen at <strong>v2.0.0</strong>, every future Spielcade original inherits this entire 60 FPS WebGPU + WebGL2 foundation out of the box. Launch <a href="/games/cyber-canyon-drift">Cyber-Canyon Drift v1.0</a> now and claim your verified spot on the Global Arena.</p>
    `,
  },

  'building-sub-150kb-rust-webgpu-racing-engine': {
    slug: 'building-sub-150kb-rust-webgpu-racing-engine',
    title: 'How We Built a 118 KB WebGPU 3D Racing Engine in Rust & WebAssembly',
    description:
      'A deep engineering breakdown of how Spielcade compiles a 5-pass HDR Bloom PBR 3D racing engine from Rust and wgpu into a 118 KB Brotli WebAssembly binary.',
    category: 'Engine Engineering',
    readTime: 8,
    keywords: [
      'Rust WebAssembly',
      'WebGPU',
      'wgpu',
      '3D browser game engine',
      'HDR Bloom WGSL',
      'Spielcade engineering',
    ],
    author: {
      name: 'MD Abu Hanif Mia',
      avatar: '/logo.png',
    },
    date: '2026-12-04T09:00:00Z',
    coverImage: '/games/cyber-canyon-drift/cover.webp',
    content: `
      <h2>Why We Abandoned Heavy JavaScript 3D Frameworks</h2>
      <p>Most browser-based 3D games ship between 12 MB and 45 MB of bundled engine runtime before a single frame renders. Between monolithic WebGL wrapper layers, garbage-collected JavaScript animation loops, and uncompressed PNG textures, players routinely wait ten seconds on mobile or mid-range connections just to see a start button. When we rebooted Spielcade around exclusive custom-built 3D originals, we enforced a strict engineering ceiling: our primary WebGPU WebAssembly bootstrap had to stay well under 1.5 MB Brotli and render its first frame in under two seconds globally.</p>

      <p>To hit that bar without sacrificing physically based lighting, we engineered <strong>spielcade-engine</strong> directly in Rust on top of <code>wgpu 24</code>, <code>glam</code>, and <code>bytemuck</code>. Every triangle, uniform struct, and fixed-timestep physics tick compiles straight to linear WebAssembly memory with zero JavaScript garbage-collection spikes.</p>

      <h2>The Dual-Backend Feature Split Breakthrough (118 KB vs. 571 KB)</h2>
      <p>Compiling a naive <code>wgpu</code> project to <code>wasm32-unknown-unknown</code> with both WebGPU and WebGL2 enabled in the same binary forces the entire <code>wgpu-core</code> software validation stack and the <code>naga</code> WGSL-to-GLSL cross-compiler into your download — inflating a release binary past 3.5 MB raw even when the player is running Chrome or Edge with native WebGPU.</p>

      <p>Instead, we split our Cargo features into two razor-focused compilation targets:</p>
      <ul>
        <li><strong>Primary WebGPU Target (<code>--features webgpu</code>):</strong> Enables <code>wgpu/webgpu</code> and <code>wgpu/wgsl</code> directly against the browser's native GPU bindings without bundling <code>wgpu-core</code> or <code>naga</code>. With <code>opt-level = "z"</code>, fat LTO, single codegen unit, and Brotli-11 compression, the complete <strong>Cyber-Canyon Drift v0.2.0</strong> engine compiles down to just <strong>118.1 KB Brotli</strong> (480.5 KB raw).</li>
        <li><strong>Automatic WebGL2 Fallback (<code>--features webgl-fallback</code>):</strong> Compiles a parallel <code>game_webgl2.wasm</code> bundle (571.7 KB Brotli) that our Web Worker streams automatically only on browsers or older GPUs where <code>navigator.gpu.requestAdapter()</code> is unavailable.</li>
      </ul>

      <h2>Five-Pass HDR Bloom & Procedural PBR on WebGPU</h2>
      <p>Small binary size does not have to mean flat retro visuals. Inside our 118 KB binary, <code>PbrRenderer</code> orchestrates a five-pass linear HDR pipeline using <code>Rgba16Float</code> render targets (with automatic capability negotiation down to <code>Rgba8Unorm</code> on constrained WebGL2 adapters):</p>
      <ol>
        <li><strong>Procedural Stormy Twilight Skybox:</strong> A three-vertex full-screen pass evaluates multi-octave fractional Brownian motion storm clouds and horizon atmospheric scattering directly from the inverse view-projection matrix.</li>
        <li><strong>Linear HDR PBR Geometry Pass:</strong> Cook-Torrance GGX microfacet specular lighting plus a secondary automotive wet-clearcoat Fresnel lobe, dual directional twilight lighting, moving headlights, tail-light bounce, and an analytical under-car contact shadow evaluated directly inside the wet-asphalt highway shader.</li>
        <li><strong>Single-Draw-Call Additive 3D VFX:</strong> Drift sparks with wet-road bounce, tire spray mist, twin crimson tail-light laser trails, and diagonal monsoon rain streaks stream into a single pre-allocated dynamic vertex buffer with zero per-frame heap allocations.</li>
        <li><strong>Half-Resolution Separable Bloom:</strong> A soft-knee bright-pass extractor isolates emissive radiance above 0.85 luminance and blurs it horizontally and vertically so LED lightbars, holographic sector arches, and drift sparks bloom naturally.</li>
        <li><strong>ACES Filmic Composite:</strong> Combines the linear scene with volumetric bloom, radial Nitro Overdrive vignette, ACES Filmic tone mapping, and exact sRGB gamma encoding.</li>
      </ol>

      <h2>Lessons Learned From Strict Dawn/Tint WGSL Validation</h2>
      <p>One crucial lesson from shipping real WebGPU code to production Chrome browsers is that WebGPU shader validation errors are asynchronous — an invalid WGSL statement will not panic Rust at startup, but will silently invalidate the render pipeline. During our first live deployment, Chrome's Tint compiler flagged three subtle traps: Rust-style <code>let x = if (...)</code> expressions, inverted <code>smoothstep(high, low, x)</code> bounds, and negative bases passed into <code>pow(x, 2.0)</code>. We now lock those invariants with automated unit tests inside our <code>spielcade-abi</code> workspace crate before every immutable release to Cloudflare R2.</p>

      <h2>Try the Live Engine</h2>
      <p>You can inspect real-time FPS, frame time, and GPU backend negotiation live right now in <a href="/games/cyber-canyon-drift">Cyber-Canyon Drift</a>, streamed directly from our global Cloudflare R2 edge CDN.</p>
    `,
  },

  'offscreen-canvas-web-workers-zero-stutter-60fps': {
    slug: 'offscreen-canvas-web-workers-zero-stutter-60fps',
    title: 'Zero Main-Thread Stutter: Running 3D WebGPU Inside OffscreenCanvas Workers',
    description:
      'How Spielcade isolates Rust WebAssembly game loops on dedicated Web Workers with OffscreenCanvas for smooth frame pacing without COOP/COEP breaking OAuth or ads.',
    category: 'Web Performance',
    readTime: 7,
    keywords: [
      'OffscreenCanvas',
      'Web Workers 3D',
      'WebGPU performance',
      'COOP COEP AdSense',
      'Next.js 15 game cockpit',
    ],
    author: {
      name: 'MD Abu Hanif Mia',
      avatar: '/logo.png',
    },
    date: '2026-12-03T14:00:00Z',
    coverImage: '/games/cyber-canyon-drift/cover.webp',
    content: `
      <h2>The Hidden Enemy of Browser Frame Pacing: React Hydration & DOM Work</h2>
      <p>Even a beautifully optimized WebGPU shader will drop frames if its <code>requestAnimationFrame</code> loop shares the browser's main UI thread with React state transitions, Supabase Realtime WebSocket callbacks, DOM layout recalculations, or third-party scripts. A single 22-millisecond garbage collection pause on the main thread turns a locked 60 FPS drift corner into a jarring stutter.</p>

      <p>To eliminate main-thread contention completely, every game on Spielcade 2.0 executes inside a dedicated module Web Worker powered by <code>HTMLCanvasElement.transferControlToOffscreen()</code>.</p>

      <h2>Why We Deliberately Avoid Global COOP/COEP Headers</h2>
      <p>Many WebAssembly tutorials immediately recommend enabling <code>Cross-Origin-Opener-Policy: same-origin</code> and <code>Cross-Origin-Embedder-Policy: require-corp</code> globally to unlock <code>SharedArrayBuffer</code> and pthreads. For an open web gaming platform, global cross-origin isolation carries severe real-world trade-offs: it breaks OAuth login popups from Google and GitHub, blocks cross-origin avatar CDNs, and prevents standard ad network creatives from rendering safely below the fold.</p>

      <p>Our architecture proves you do not need global COOP/COEP to achieve silky multi-threaded web gaming. By transferring the <code>OffscreenCanvas</code> handle into a dedicated single-threaded Rust WASM Worker:</p>
      <ul>
        <li>All WebGPU command encoding, 60 Hz deterministic physics stepping, and particle buffer updates run 100% off the React main thread.</li>
        <li>The main thread handles only lightweight keyboard, touch, and Gamepad API listeners plus a 10 Hz throttled telemetry HUD update — keeping main-thread CPU usage near zero during gameplay.</li>
        <li>OAuth sign-in flows, Supabase Realtime leaderboard updates, and future policy-safe below-the-fold ad containers continue functioning seamlessly on the apex origin.</li>
      </ul>

      <h2>Designing the Engine-Agnostic SpielcadeAbiV1 Bridge</h2>
      <p>Because our long-term roadmap supports both Rust (<code>wgpu</code>) and C++20 (<code>Emscripten</code>) titles without modifying Next.js core code, our Worker runtime speaks a strictly typed bidirectional protocol defined in <code>@spielcade/wasm-abi</code>:</p>
      <ul>
        <li><strong>Host → Worker:</strong> <code>INIT</code> (transfers <code>OffscreenCanvas</code> + Zod-validated manifest + server-issued <code>runSeed</code>), <code>RESIZE</code>, <code>INPUT_KEY</code>, <code>INPUT_POINTER</code>, <code>INPUT_GAMEPAD</code>, <code>LOAD_SAVE_RESPONSE</code>, <code>PAUSE</code>, <code>RESUME</code>, and <code>RESTART</code>.</li>
        <li><strong>Worker → Host:</strong> <code>BOOT_PROGRESS</code> (streaming download percentage), <code>READY</code> (negotiated backend &amp; TTFF milliseconds), <code>TELEMETRY</code> (10 Hz FPS, speed, lap, nitro, score), <code>SAVE_REQUEST</code>, and <code>RUN_COMPLETE</code>.</li>
      </ul>

      <h2>Zero-Download Procedural WebAudio on the Main Thread</h2>
      <p>Since <code>AudioContext</code> lives on the Window context rather than inside Web Workers, we decoupled audio synthesis cleanly from rendering. Live 10 Hz telemetry from the Worker drives our procedural WebAudio turbine synthesizer on the main thread, sweeping twin detuned sawtooth/triangle oscillators with vehicle RPM, modulating bandpass-filtered pink noise for wet-asphalt tire spray during drifts, and firing pentatonic harmonic chimes on every sector gate — adding <strong>0 KB</strong> of audio file downloads.</p>

      <h2>Instant Cold Starts via Cloudflare R2 Immutable Versioning</h2>
      <p>Every compiled WASM release is published to versioned immutable paths on <code>cdn.spielcade.com</code> with <code>Cache-Control: public, max-age=31536000, immutable</code>, strict CORS headers exposing <code>Content-Length</code> for live boot progress bars, and <code>application/wasm</code> MIME typing so browsers compile WebAssembly chunks on the fly via <code>WebAssembly.instantiateStreaming()</code>.</p>
    `,
  },

  'hmac-anti-cheat-verified-browser-leaderboards': {
    slug: 'hmac-anti-cheat-verified-browser-leaderboards',
    title: 'Defeating DevTools Cheats: HMAC-SHA256 Sessions & Polyglot WASM Digests',
    description:
      'How Spielcade secures competitive global browser leaderboards by revoking direct Supabase client inserts and verifying deterministic telemetry digests across Rust, C++20, and TypeScript.',
    category: 'Security & Backend',
    readTime: 6,
    keywords: [
      'browser game anti-cheat',
      'Supabase RLS security',
      'HMAC-SHA256 leaderboard',
      'Rust WebAssembly verification',
      'competitive leaderboards',
    ],
    author: {
      name: 'MD Abu Hanif Mia',
      avatar: '/logo.png',
    },
    date: '2026-12-02T11:30:00Z',
    coverImage: '/games/cyber-canyon-drift/cover-og.jpg',
    content: `
      <h2>Why Most Browser Leaderboards Are Broken Within Five Minutes</h2>
      <p>Open DevTools on almost any casual browser gaming portal and you will see the same classic vulnerability: the client sends a raw <code>POST /scores { game_id, score: 9999999 }</code> directly to a backend endpoint or an open Supabase PostgREST table policy. Within minutes, automated scripts flood the top ten with impossible scores, destroying competitive motivation for legitimate players.</p>

      <p>When rebuilding Spielcade's Global Arena on Next.js 15 and Supabase, we engineered a multi-layered server-authoritative verification pipeline that eliminates trivial client forgery while preserving instant zero-latency restarts.</p>

      <h2>Layer 1: Revoking Direct Client Score Inserts in PostgreSQL RLS</h2>
      <p>Our first security invariant lives directly at the database layer. In our Phase 2 Supabase migration, we dropped client-side <code>INSERT</code> policies on <code>public.scores</code> completely. Even an authenticated user with a valid Supabase JWT cannot insert a score directly via the PostgREST API. All verified scores must pass through our <code>SECURITY DEFINER</code> PostgreSQL RPC (<code>public.record_verified_score</code>), invoked exclusively by our server-side verification edge route.</p>

      <h2>Layer 2: Server-Issued HMAC-SHA256 Run Sessions</h2>
      <p>Before a player crosses the start line (and every time they press <code>R</code> to restart), <code>SpielcadeHostBridge</code> calls <code>POST /api/sessions/start</code>. The edge handler:</p>
      <ol>
        <li>Creates a single-use row in <code>public.game_sessions</code> with a cryptographically random <code>nonce</code>, a deterministic <code>run_seed</code>, and a strict expiration timestamp.</li>
        <li>Signs the session payload (<code>sid</code>, <code>uid</code>, <code>slug</code>, <code>seed</code>, <code>nonce</code>, <code>exp</code>) using an edge-only <code>SESSION_SIGNING_SECRET</code> via HMAC-SHA256.</li>
        <li>Injects the <code>run_seed</code> into WebAssembly memory inside the OffscreenCanvas Worker.</li>
      </ol>

      <h2>Layer 3: Bit-Exact Polyglot Deterministic Telemetry Digests</h2>
      <p>Throughout a run in <a href="/games/cyber-canyon-drift">Cyber-Canyon Drift</a>, our Rust physics engine enforces strictly monotonic progression across all 24 sector checkpoints (2 laps × 12 gates), preventing reverse-farming or checkpoint skipping. Upon crossing the Lap 2 finish arch, Rust computes a 64-bit deterministic telemetry digest directly from <code>slug | run_seed | score | duration_ms | checkpoints</code> inside compiled WebAssembly memory.</p>

      <p>Because Spielcade supports both Rust and C++20 engines alongside our TypeScript edge verification route, we maintain bit-exact parity of this digest function across three languages — <code>engines/spielcade-abi</code> (Rust), <code>engines/cpp-core/include/spielcade_abi.hpp</code> (C++20), and <code>@spielcade/wasm-abi</code> (TypeScript) — continuously verified against a shared golden vector (<code>v1_eafe91b0bf99ef1b</code>) in our automated test suites.</p>

      <h2>Layer 4: Server Bounds & Plausibility Enforcement</h2>
      <p>When <code>POST /api/sessions/submit</code> receives a finished run, our edge API validates five checks atomically before writing to the leaderboard:</p>
      <ul>
        <li>HMAC-SHA256 token signature integrity and expiration window.</li>
        <li>Single-use session consumption (blocking replay attacks).</li>
        <li>Server wall-clock elapsed duration against the game manifest's <code>minRunDurationMs</code> floor.</li>
        <li>Per-game score-per-second velocity ceiling (<code>maxScorePerSecond</code>) and <code>maxAbsoluteScore</code> bounds declared in the plugin manifest.</li>
        <li>Exact telemetry digest match against the server-stored <code>run_seed</code>.</li>
      </ul>

      <p>Once verified, the score commits to PostgreSQL, triggers XP and level progression on the player's profile, and broadcasts live within milliseconds over Supabase Realtime directly into the <strong>Live Arena</strong> rail beside the 3D canvas.</p>
    `,
  },

  'cyber-canyon-drift-behind-the-scenes-pbr-physics': {
    slug: 'cyber-canyon-drift-behind-the-scenes-pbr-physics',
    title: 'Inside Cyber-Canyon Drift: Wet-Asphalt PBR Shaders, Slip Physics & Ghost Racing',
    description:
      'Go behind the scenes of Spielcade flagship #1: designing tactile arcade-sim drift physics, procedural rain-puddle reflections, and cloud-synced holographic ghost rivals.',
    category: 'Game Design',
    readTime: 7,
    keywords: [
      'Cyber-Canyon Drift',
      '3D drift physics',
      'wet asphalt shader',
      'ghost racing replay',
      'Spielcade Originals',
    ],
    author: {
      name: 'MD Abu Hanif Mia',
      avatar: '/logo.png',
    },
    date: '2026-12-01T16:00:00Z',
    coverImage: '/games/cyber-canyon-drift/cover.webp',
    content: `
      <h2>Designing a 5-Second Hook With a High Competitive Ceiling</h2>
      <p>When designing <a href="/games/cyber-canyon-drift">Cyber-Canyon Drift</a> as the inaugural title of Spielcade 2.0, we focused on the sweet spot that makes time-trial racers endlessly replayable: anyone can launch into a dramatic 35-degree drift on their very first turn, yet shaving two full seconds off a 2-lap personal best requires mastering slip angles, drift-chain banking, and apex boost pad alignment.</p>

      <h2>Decoupled Velocity-vs-Heading Drift Simulation</h2>
      <p>Pure simulation tire models (like Pacejka magic formulas) often feel unforgiving on a keyboard, whereas overly simplified arcade cars feel like they are glued to invisible rails. Our Rust vehicle controller runs at a deterministic 60 Hz fixed timestep and decouples the car's facing heading from its horizontal velocity vector.</p>

      <p>During normal grip driving, high lateral tire damping keeps the VX-09 Obsidian Viper planted up to 266 km/h. Tapping <code>Space</code> above 85 km/h lowers rear lateral grip while increasing yaw authority and introducing controlled forward drift thrust. Players can smoothly counter-steer to widen their line or lean deeper into a 45-degree slide through hairpins — visually reinforced by animated front steering wheels, body roll banking, glowing brake/drift lightbars, and fiery golden sparks shooting off the rear diffuser.</p>

      <h2>Risk-Reward Combo Economy & Nitro Overdrive</h2>
      <p>Speed alone will not claim #1 on the Global Arena. Holding an unbroken slip angle above nine degrees builds an unbanked drift chain while scaling your multiplier from <code>1.0x</code> up to <code>4.0x</code> and rapidly recharging your Nitro Overdrive capacitor. Straightening the nose cleanly banks the amplified score permanently; scraping hard into a cliffside steel guardrail shatters 75% of the unbanked pool and resets the multiplier. Saving Nitro Overdrive for straight exits and chaining directly across the six glowing razor-lime apex boost pads surges velocity up to <strong>348 km/h</strong>.</p>

      <h2>Procedural Monsoon Atmosphere & Wet-Asphalt Reflections</h2>
      <p>To evoke a rain-drenched coastal basalt rift without downloading multi-megabyte texture packs, our WGSL highway shader layers multi-octave organic rain puddles over porous asphalt micro-grain. Dry asphalt stays matte at roughness 0.56 while standing puddles drop to mirror-like 0.035 roughness with animated raindrop ripples and an automotive clearcoat specular layer that reflects our stormy twilight cloud dome, overhead checkpoint arches, and crimson tail lightbar.</p>

      <h2>Holographic Ghost Rivals & Cloud Saves</h2>
      <p>Nothing pushes a driver harder than watching a glowing rival pull half a car length ahead into a blind canyon hairpin. On your first run, a built-in 64-second <strong>Studio Par Ghost</strong> carves an optimal apex line directly in front of you as a translucent screen-dithered Fresnel hologram. Whenever you set a new Personal Best, your quantized 10 Hz position and yaw trajectory (~4 KB compact JSON) syncs automatically to your Supabase cloud save slot (<code>pb_ghost_v1</code>) so you can chase your own fastest ghost across any device.</p>

      <h2>What Comes Next on the Roadmap</h2>
      <p>Cyber-Canyon Drift v0.2.0 is only the opening chapter. Next, we are planning a full next-generation physics and environment upgrade integrating dedicated rigid-body vehicle suspension physics and high-detail Blender KTX2/Meshopt 3D worlds across Cyber-Canyon Drift and upcoming Spielcade exclusive originals.</p>
    `,
  },
};

export function getBlogPost(slug: string): BlogPost | undefined {
  return blogRegistry[slug];
}

export function getAllBlogPosts(): BlogPost[] {
  return Object.values(blogRegistry).sort(
    (a, b) => new Date(b.date).getTime() - new Date(a.date).getTime()
  );
}
