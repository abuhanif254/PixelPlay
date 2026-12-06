## Core Sandbox Engine Mechanics (Spielcade Engine v3.0)

### Procedural 2/3/4-Way Dhaka Road Network
An infinite stateless road graph guarantees border-exact continuity across every chunk with zero dead-ends, mixing 4-lane **Arterial Boulevards** (`60 km/h`, double yellow centerlines), 2-lane **City Streets** (`40 km/h`), **3-way T-junctions**, and **4-way signalized crossroads** complete with zebra crosswalks and stop lines.

### Multi-Surface 120 Hz Rapier3D Physics
Every Ring-0 chunk dynamically attaches a multi-material BVH trimesh separating paved `WetAsphalt` roads (`y = 0.035m`), driveable beveled `+0.16m` black-and-white concrete footpaths (`ApexCurb`), and soft `ParkGrass` playground turf (`y = 0.0m`), paired with exact building collision envelopes.

### Zero-Stall OPFS Caching & GPU Hardware Instancing
All modular Blender 5.3 `.glb` kits (`dhaka_buildings.glb`, `dhaka_street_life.glb`, `vx09_hypercar.glb`) and 1024px WebP PBR atlases cache locally inside the browser's Origin Private File System (OPFS) and render via growable GPU hardware instancing plus dedicated alpha-blended Fresnel glass pipelines for smooth 60 FPS exploration.
