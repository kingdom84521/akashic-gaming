//! 畫在整個畫面最上層的粒子特效（爆開、光環、斬擊、光束、投射物）。

use leptos::prelude::request_animation_frame;
use std::cell::RefCell;
use std::f64::consts::PI;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    decay: f64,
    color: &'static str,
    size: f64,
    grav: f64,
}

thread_local! {
    static PARTS: RefCell<Vec<Particle>> = const { RefCell::new(Vec::new()) };
    static RUNNING: RefCell<bool> = const { RefCell::new(false) };
}

fn rnd() -> f64 {
    js_sys::Math::random()
}

fn push(p: Particle) {
    PARTS.with(|ps| ps.borrow_mut().push(p));
    start();
}

pub fn burst(x: f64, y: f64, color: &'static str, n: usize, speed: f64, size: f64) {
    for _ in 0..n {
        let a = rnd() * PI * 2.0;
        let s = rnd() * speed + 1.0;
        push(Particle { x, y, vx: a.cos() * s, vy: a.sin() * s - 1.0, life: 1.0, decay: 0.015 + rnd() * 0.02, color, size: size * (0.5 + rnd()), grav: 0.12 });
    }
}

pub fn ring(x: f64, y: f64, r: f64, color: &'static str, n: usize, speed: f64, size: f64) {
    for i in 0..n {
        let a = PI * 2.0 * i as f64 / n as f64 + rnd() * 0.1;
        let s = speed * (0.6 + rnd() * 0.8);
        push(Particle { x: x + a.cos() * r, y: y + a.sin() * r, vx: a.cos() * s, vy: a.sin() * s, life: 1.0, decay: 0.02 + rnd() * 0.015, color, size: size * (0.5 + rnd()), grav: 0.15 });
    }
}

pub fn slash(x: f64, y: f64, color: &'static str) {
    let a = -PI / 4.0 + (rnd() - 0.5) * 0.6;
    for i in -18..=18 {
        let i = i as f64;
        push(Particle { x: x + a.cos() * i * 7.0, y: y + a.sin() * i * 7.0, vx: a.cos() * 2.0, vy: a.sin() * 2.0, life: 1.0, decay: 0.05, color, size: 7.0 - i.abs() / 3.5, grav: 0.0 });
    }
}

pub fn beam(from: Point, to: Point, color: &'static str, width: f64) {
    let n = 70;
    for i in 0..n {
        let t = i as f64 / n as f64;
        push(Particle {
            x: from.x + (to.x - from.x) * t + (rnd() - 0.5) * 14.0 * width,
            y: from.y + (to.y - from.y) * t + (rnd() - 0.5) * 14.0 * width,
            vx: (rnd() - 0.5) * 2.0, vy: (rnd() - 0.5) * 2.0, life: 1.0, decay: 0.03 + rnd() * 0.02, color, size: (5.0 + rnd() * 6.0) * width, grav: 0.0,
        });
    }
}

/// 從 from 飛到 to（拋物線），到了之後呼叫 on_hit
pub fn projectile(from: Point, to: Point, color: &'static str, ms: f64, size: f64, on_hit: impl FnOnce() + 'static) {
    let t0 = now();
    fn step(from: Point, to: Point, color: &'static str, ms: f64, size: f64, t0: f64, on_hit: Box<dyn FnOnce()>) {
        let p = ((now() - t0) / ms).min(1.0);
        let e = p * p;
        let x = from.x + (to.x - from.x) * e;
        let y = from.y + (to.y - from.y) * e - (p * PI).sin() * 80.0;
        for _ in 0..(4.0 * size) as usize {
            push(Particle { x: x + (rnd() - 0.5) * 10.0 * size, y: y + (rnd() - 0.5) * 10.0 * size, vx: rnd() - 0.5, vy: rnd() - 0.5, life: 1.0, decay: 0.06, color, size: (6.0 + rnd() * 6.0) * size, grav: 0.0 });
        }
        if p < 1.0 {
            request_animation_frame(move || step(from, to, color, ms, size, t0, on_hit));
        } else {
            on_hit();
        }
    }
    request_animation_frame(move || step(from, to, color, ms, size, t0, Box::new(on_hit)));
}

pub fn now() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map(|p| p.now()).unwrap_or(0.0)
}

fn canvas() -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let cv: HtmlCanvasElement = web_sys::window()?.document()?.get_element_by_id("fx")?.dyn_into().ok()?;
    let cx = cv.get_context("2d").ok()??.dyn_into().ok()?;
    Some((cv, cx))
}

/// 有粒子時才跑動畫迴圈，畫完就停
fn start() {
    if RUNNING.with(|r| r.replace(true)) {
        return;
    }
    request_animation_frame(frame);
}

fn frame() {
    let Some((cv, c)) = canvas() else {
        RUNNING.with(|r| *r.borrow_mut() = false);
        return;
    };
    let w = web_sys::window().unwrap();
    let dpr = w.device_pixel_ratio();
    let (iw, ih) = (w.inner_width().ok().and_then(|x| x.as_f64()).unwrap_or(0.0), w.inner_height().ok().and_then(|x| x.as_f64()).unwrap_or(0.0));
    if cv.width() != (iw * dpr) as u32 || cv.height() != (ih * dpr) as u32 {
        cv.set_width((iw * dpr) as u32);
        cv.set_height((ih * dpr) as u32);
        let _ = cv.style().set_property("width", &format!("{iw}px"));
        let _ = cv.style().set_property("height", &format!("{ih}px"));
    }
    let _ = c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    c.clear_rect(0.0, 0.0, iw, ih);
    let _ = c.set_global_composite_operation("lighter");
    let alive = PARTS.with(|ps| {
        let mut ps = ps.borrow_mut();
        ps.retain(|p| p.life > 0.0);
        for p in ps.iter_mut() {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += p.grav;
            p.vx *= 0.98;
            p.life -= p.decay;
            c.set_global_alpha(p.life.max(0.0));
            c.set_fill_style_str(p.color);
            c.begin_path();
            let _ = c.arc(p.x, p.y, (p.size * p.life).max(0.5), 0.0, PI * 2.0);
            c.fill();
        }
        !ps.is_empty()
    });
    c.set_global_alpha(1.0);
    let _ = c.set_global_composite_operation("source-over");
    if alive {
        request_animation_frame(frame);
    } else {
        c.clear_rect(0.0, 0.0, iw, ih);
        RUNNING.with(|r| *r.borrow_mut() = false);
    }
}
