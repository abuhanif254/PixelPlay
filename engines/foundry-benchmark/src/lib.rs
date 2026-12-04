//! Spielcade Foundry — Phase 3 3D PBR Benchmark Room (Rust + wgpu -> WASM)
//!
//! Renders an interactive, 60 FPS AAA-style PBR showroom inside an OffscreenCanvas
//! Web Worker with wet-asphalt specular reflections, metallic roughness calibration
//! spheres, rotating kinetic chrome torus, baked AO monoliths, and bit-exact
//! SpielcadeAbiV1 telemetry & run digest reporting.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use spielcade_engine::mesh::{
    build_monolith_box, build_studio_floor, build_torus, build_uv_sphere,
};
use spielcade_engine::{
    compute_deterministic_run_digest, Camera, FramePacer, InputState, PbrRenderer,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

struct FoundryScene {
    renderer: PbrRenderer,
    camera: Camera,
    pacer: FramePacer,
    input: InputState,
    slug: String,
    run_seed: u64,
    elapsed_sec: f32,
    run_elapsed_ms: f32,
    score: f32,
    checkpoints: u32,
    speed_kmh: f32,
    paused: bool,
    destroyed: bool,
    last_ts_ms: f64,
    last_telemetry_ms: f64,
    torus_obj: usize,
    core_obj: usize,
    orbit_objs: [usize; 4],
    accent_rgb: [f32; 3],
    on_event: Option<js_sys::Function>,
}

thread_local! {
    static ACTIVE_SCENE: RefCell<Option<Rc<RefCell<FoundryScene>>>> = const { RefCell::new(None) };
}

fn now_ms() -> f64 {
    let global = js_sys::global();
    if let Ok(perf) = js_sys::Reflect::get(&global, &JsValue::from_str("performance")) {
        if let Some(p) = perf.dyn_ref::<web_sys::Performance>() {
            return p.now();
        }
    }
    js_sys::Date::now()
}

fn schedule_raf(cb: &Closure<dyn FnMut(f64)>) {
    let global = js_sys::global();
    if let Ok(raf) = js_sys::Reflect::get(&global, &JsValue::from_str("requestAnimationFrame")) {
        if let Some(raf_fn) = raf.dyn_ref::<js_sys::Function>() {
            let _ = raf_fn.call1(&global, cb.as_ref().unchecked_ref());
        }
    }
}

fn emit_event(cb: &Option<js_sys::Function>, event_type: &str, payload: JsValue) {
    if let Some(func) = cb {
        let _ = func.call2(&JsValue::NULL, &JsValue::from_str(event_type), &payload);
    }
}

impl FoundryScene {
    fn build(
        mut renderer: PbrRenderer,
        slug: String,
        width: u32,
        height: u32,
        run_seed: u64,
        on_event: Option<js_sys::Function>,
    ) -> Self {
        let floor_mesh = renderer.upload_mesh(&build_studio_floor(28.0));
        let torus_mesh = renderer.upload_mesh(&build_torus(1.35, 0.34, 48, 24));
        let sphere_mesh = renderer.upload_mesh(&build_uv_sphere(0.52, 24, 36));
        let pillar_mesh = renderer.upload_mesh(&build_monolith_box(0.42, 2.2, 0.42));

        // 1. Wet-asphalt reflective floor (material_type = 1.0)
        renderer.add_object(
            floor_mesh,
            Mat4::IDENTITY,
            [0.035, 0.04, 0.055, 0.0],
            0.2,
            0.22,
            1.0,
        );

        // 2. Central kinetic chrome torus
        let torus_obj = renderer.add_object(
            torus_mesh,
            Mat4::from_translation(Vec3::new(0.0, 1.85, 0.0)),
            [0.86, 0.91, 0.98, 0.0],
            0.96,
            0.12,
            0.0,
        );

        // 3. Levitating emissive energy core
        let core_obj = renderer.add_object(
            sphere_mesh,
            Mat4::from_translation(Vec3::new(0.0, 1.85, 0.0)) * Mat4::from_scale(Vec3::splat(0.75)),
            [0.0, 0.90, 1.0, 1.35],
            0.1,
            0.15,
            0.0,
        );

        // 4. Four orbital PBR roughness calibration spheres (0.08 -> 0.82)
        let roughness_levels = [0.08_f32, 0.28, 0.55, 0.82];
        let colors = [
            [0.95, 0.96, 1.0, 0.0],
            [1.0, 0.18, 0.33, 0.0],
            [0.78, 1.0, 0.0, 0.0],
            [1.0, 0.69, 0.12, 0.0],
        ];
        let mut orbit_objs = [0usize; 4];
        for i in 0..4 {
            let angle = (i as f32) * std::f32::consts::FRAC_PI_2;
            let pos = Vec3::new(angle.cos() * 3.1, 0.68, angle.sin() * 3.1);
            orbit_objs[i] = renderer.add_object(
                sphere_mesh,
                Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(0.78)),
                colors[i],
                0.88,
                roughness_levels[i],
                0.0,
            );
        }

        // 5. Six cyber monolith pillars framing the foundry arena
        for i in 0..6 {
            let angle = (i as f32) * (std::f32::consts::TAU / 6.0) + 0.3;
            let pos = Vec3::new(angle.cos() * 7.6, 2.2, angle.sin() * 7.6);
            let rot = Quat::from_rotation_y(-angle);
            renderer.add_object(
                pillar_mesh,
                Mat4::from_rotation_translation(rot, pos),
                [0.09, 0.11, 0.16, 0.0],
                0.55,
                0.35,
                0.0,
            );
        }

        let camera = Camera::new(width as f32 / height.max(1) as f32);
        let now = now_ms();

        Self {
            renderer,
            camera,
            pacer: FramePacer::new(60),
            input: InputState::default(),
            slug,
            run_seed,
            elapsed_sec: 0.0,
            run_elapsed_ms: 0.0,
            score: 0.0,
            checkpoints: 0,
            speed_kmh: 140.0,
            paused: false,
            destroyed: false,
            last_ts_ms: now,
            last_telemetry_ms: now,
            torus_obj,
            core_obj,
            orbit_objs,
            accent_rgb: [0.0, 0.90, 1.0],
            on_event,
        }
    }

    fn tick(&mut self, dt: f32) {
        self.elapsed_sec += dt;
        self.run_elapsed_ms += dt * 1000.0;

        let steer = self.input.steer();
        let throttle = self.input.throttle();
        let boost = if self.input.is_down(InputState::KEY_BOOST)
            || self.input.is_down(InputState::KEY_DRIFT)
        {
            1.65
        } else {
            1.0
        };

        let (pdx, pdy) = self.input.consume_pointer_delta();
        self.camera.yaw += (0.32 + steer * 1.45) * dt + pdx * 0.004;
        self.camera.pitch = (self.camera.pitch + pdy * 0.003).clamp(0.14, 0.85);
        self.camera.distance = (self.camera.distance - throttle * dt * 3.0).clamp(4.2, 10.5);

        self.speed_kmh = (self.speed_kmh + ((140.0 * boost) - self.speed_kmh) * dt * 2.5).clamp(80.0, 320.0);
        let drift_mult = if steer.abs() > 0.1 || boost > 1.1 { 2.2 } else { 1.0 };
        self.score += self.speed_kmh * dt * 0.45 * drift_mult;
        self.checkpoints = (self.elapsed_sec / 2.5) as u32;

        // Animate central torus & emissive core
        let torus_rot = Quat::from_euler(
            glam::EulerRot::YXZ,
            self.elapsed_sec * 0.85 * boost,
            self.elapsed_sec * 0.55,
            0.35,
        );
        let bob = (self.elapsed_sec * 2.1).sin() * 0.16;
        self.renderer.update_object_transform(
            self.torus_obj,
            Mat4::from_rotation_translation(torus_rot, Vec3::new(0.0, 1.85 + bob, 0.0)),
        );

        let core_pulse = 0.72 + (self.elapsed_sec * 4.0).sin() * 0.07;
        self.renderer.update_object_transform(
            self.core_obj,
            Mat4::from_translation(Vec3::new(0.0, 1.85 + bob, 0.0))
                * Mat4::from_scale(Vec3::splat(core_pulse)),
        );

        // Animate orbital calibration spheres
        for (i, &obj_idx) in self.orbit_objs.iter().enumerate() {
            let base_angle = (i as f32) * std::f32::consts::FRAC_PI_2;
            let angle = base_angle + self.elapsed_sec * 0.65 * boost;
            let y = 0.72 + (self.elapsed_sec * 2.4 + base_angle).sin() * 0.18;
            let pos = Vec3::new(angle.cos() * 3.1, y, angle.sin() * 3.1);
            self.renderer.update_object_transform(
                obj_idx,
                Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(0.78)),
            );
        }
    }

    fn frame(&mut self, ts_ms: f64) {
        if self.destroyed {
            return;
        }
        let raw_dt = ((ts_ms - self.last_ts_ms) / 1000.0) as f32;
        self.last_ts_ms = ts_ms;

        if !self.paused {
            let steps = self.pacer.advance(raw_dt.max(0.001));
            if let Some(new_scale) = self.pacer.take_scale_update() {
                self.renderer.set_render_scale(new_scale);
            }
            for _ in 0..steps {
                let dt = self.pacer.fixed_dt;
                self.tick(dt);
            }
        }

        let pl_angle = self.elapsed_sec * 1.15;
        let point_light = Vec3::new(pl_angle.cos() * 4.5, 2.8, pl_angle.sin() * 4.5);
        self.renderer
            .render(&self.camera, self.elapsed_sec, self.accent_rgb, point_light);

        // Emit throttled telemetry (~8 Hz) to keep Host Bridge overhead near 0%
        if ts_ms - self.last_telemetry_ms >= 125.0 {
            self.last_telemetry_ms = ts_ms;
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"fps".into(), &JsValue::from(self.pacer.rolling_fps()));
            let _ = js_sys::Reflect::set(
                &obj,
                &"frameTimeMs".into(),
                &JsValue::from((self.pacer.rolling_frame_ms() * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(self.score as u32));
            let _ = js_sys::Reflect::set(&obj, &"speedKmh".into(), &JsValue::from(self.speed_kmh.round() as u32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"backend".into(),
                &JsValue::from_str(self.renderer.backend_label),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"state".into(),
                &JsValue::from_str(if self.paused { "paused" } else { "playing" }),
            );
            emit_event(&self.on_event, "TELEMETRY", obj.into());
        }
    }

    fn complete_run(&self) {
        let final_score = self.score as u64;
        let duration_ms = (self.run_elapsed_ms as u64).max(500);
        let cp = self.checkpoints as u64;
        let digest = compute_deterministic_run_digest(
            &self.slug,
            self.run_seed,
            final_score,
            duration_ms,
            cp,
        );

        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(final_score as u32));
        let _ = js_sys::Reflect::set(&obj, &"durationMs".into(), &JsValue::from(duration_ms as u32));
        let _ = js_sys::Reflect::set(&obj, &"checkpoints".into(), &JsValue::from(cp as u32));
        let _ = js_sys::Reflect::set(&obj, &"telemetryHash".into(), &JsValue::from_str(&digest));
        emit_event(&self.on_event, "RUN_COMPLETE", obj.into());
    }
}

/// Initializes the Rust + wgpu PBR benchmark on an OffscreenCanvas (Web Worker)
/// or HtmlCanvasElement (main-thread fallback).
#[wasm_bindgen]
pub async fn spielcade_init(
    canvas: JsValue,
    config: JsValue,
    on_event: Option<js_sys::Function>,
) -> Result<JsValue, JsValue> {
    let width = js_sys::Reflect::get(&config, &"width".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0) as u32;
    let height = js_sys::Reflect::get(&config, &"height".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0) as u32;
    let dpr = js_sys::Reflect::get(&config, &"dpr".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(1.0, 2.0) as f32;
    let run_seed = js_sys::Reflect::get(&config, &"runSeed".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as u64;
    let slug = js_sys::Reflect::get(&config, &"slug".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "spielcade-foundry".to_string());

    let pixel_w = ((width as f32) * dpr).round().max(1.0) as u32;
    let pixel_h = ((height as f32) * dpr).round().max(1.0) as u32;

    let renderer = if let Ok(offscreen) = canvas.clone().dyn_into::<web_sys::OffscreenCanvas>() {
        PbrRenderer::from_offscreen_canvas(offscreen, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else if let Ok(html_canvas) = canvas.dyn_into::<web_sys::HtmlCanvasElement>() {
        PbrRenderer::from_html_canvas(html_canvas, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else {
        return Err(JsValue::from_str("Expected OffscreenCanvas or HtmlCanvasElement"));
    };

    let backend_str = renderer.backend_label;
    let scene = Rc::new(RefCell::new(FoundryScene::build(
        renderer, slug, pixel_w, pixel_h, run_seed, on_event,
    )));

    ACTIVE_SCENE.with(|slot| {
        *slot.borrow_mut() = Some(scene.clone());
    });

    // Self-sustaining requestAnimationFrame loop inside the Worker thread
    let raf_handle: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let raf_clone = raf_handle.clone();
    let scene_loop = scene.clone();

    *raf_clone.borrow_mut() = Some(Closure::wrap(Box::new(move |ts: f64| {
        let still_alive = {
            let mut s = scene_loop.borrow_mut();
            s.frame(ts);
            !s.destroyed
        };
        if still_alive {
            if let Some(ref cb) = *raf_handle.borrow() {
                schedule_raf(cb);
            }
        }
    }) as Box<dyn FnMut(f64)>));

    if let Some(ref cb) = *raf_clone.borrow() {
        schedule_raf(cb);
    }

    Ok(JsValue::from_str(backend_str))
}

#[wasm_bindgen]
pub fn spielcade_resize(width: u32, height: u32, dpr: f32) {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            let mut s = scene.borrow_mut();
            let scale = dpr.clamp(1.0, 2.0);
            let pw = ((width as f32) * scale).round().max(1.0) as u32;
            let ph = ((height as f32) * scale).round().max(1.0) as u32;
            s.camera.aspect = (pw as f32) / (ph.max(1) as f32);
            s.renderer.resize(pw, ph);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_key(code: &str, pressed: bool) {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            let mut s = scene.borrow_mut();
            s.input.set_key_code(code, pressed);
            if pressed && code == "Enter" {
                s.complete_run();
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_pointer(dx: f32, dy: f32, _buttons: u32) {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            let mut s = scene.borrow_mut();
            s.input.pointer_dx += dx;
            s.input.pointer_dy += dy;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_pause() {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            scene.borrow_mut().paused = true;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resume() {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            let mut s = scene.borrow_mut();
            s.paused = false;
            s.last_ts_ms = now_ms();
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_restart(new_seed: u32) {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow().as_ref() {
            let mut s = scene.borrow_mut();
            s.run_seed = new_seed as u64;
            s.score = 0.0;
            s.checkpoints = 0;
            s.run_elapsed_ms = 0.0;
            s.paused = false;
            s.last_ts_ms = now_ms();
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_set_audio(_muted: bool, _volume: f32) {}

#[wasm_bindgen]
pub fn spielcade_destroy() {
    ACTIVE_SCENE.with(|slot| {
        if let Some(scene) = slot.borrow_mut().take() {
            scene.borrow_mut().destroyed = true;
        }
    });
}
