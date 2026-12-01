//! 直接加到畫面上、過一下就自己消失的東西：浮字、橫幅、震動、畫面邊緣的閃光。

use super::particles::Point;
use leptos::prelude::set_timeout;
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

pub fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

pub fn by_id(id: &str) -> Option<HtmlElement> {
    document().get_element_by_id(id)?.dyn_into().ok()
}

pub fn query(sel: &str) -> Option<HtmlElement> {
    document().query_selector(sel).ok()??.dyn_into().ok()
}

pub fn query_all(sel: &str) -> Vec<HtmlElement> {
    let Ok(list) = document().query_selector_all(sel) else { return vec![] };
    (0..list.length()).filter_map(|i| list.item(i)?.dyn_into().ok()).collect()
}

pub fn viewport() -> (f64, f64) {
    let w = web_sys::window().unwrap();
    (w.inner_width().ok().and_then(|x| x.as_f64()).unwrap_or(0.0), w.inner_height().ok().and_then(|x| x.as_f64()).unwrap_or(0.0))
}

pub fn center(el: &Element) -> Point {
    let r = el.get_bounding_client_rect();
    Point { x: r.left() + r.width() / 2.0, y: r.top() + r.height() / 2.0 }
}

pub fn after(ms: u64, f: impl FnOnce() + 'static) {
    set_timeout(f, Duration::from_millis(ms));
}

fn add_temp(class: &str, html: &str, style: &[(&str, String)], ms: u64) {
    let doc = document();
    let Ok(d) = doc.create_element("div") else { return };
    d.set_class_name(class);
    d.set_inner_html(html);
    if let Ok(h) = d.clone().dyn_into::<HtmlElement>() {
        for (k, v) in style {
            let _ = h.style().set_property(k, v);
        }
    }
    let _ = doc.body().unwrap().append_child(&d);
    after(ms, move || d.remove());
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn float_text(x: f64, y: f64, text: &str, color: &str, size: f64) {
    add_temp("floater", &esc(text), &[("left", format!("{x}px")), ("top", format!("{y}px")), ("color", color.into()), ("font-size", format!("{size}px"))], 1000);
}

/// 畫面中央的大標題。同時只會有一個，新的會取代舊的
pub fn banner(text: &str, sub: Option<&str>) {
    for b in query_all(".banner") {
        b.remove();
    }
    let html = format!("{}{}", esc(text), sub.map(|s| format!("<small>{}</small>", esc(s))).unwrap_or_default());
    add_temp("banner", &html, &[], 1600);
}

/// 答錯時在題目下方顯示正解
pub fn toast_below(anchor_id: &str, text: &str, ms: u64) {
    let Some(a) = by_id(anchor_id) else { return };
    let r = a.get_bounding_client_rect();
    add_temp("answer-toast", &esc(text), &[("left", format!("{}px", r.left() + r.width() / 2.0)), ("top", format!("{}px", r.bottom() + 8.0))], ms);
}

/// 讓 CSS 動畫重新播一次
pub fn retrigger(el: &Element, class: &str) {
    let _ = el.class_list().remove_1(class);
    if let Ok(h) = el.clone().dyn_into::<HtmlElement>() {
        let _ = h.offset_width();
    }
    let _ = el.class_list().add_1(class);
}

pub fn shake(big: bool) {
    if let Some(a) = query(".stagewrap") {
        let _ = a.class_list().remove_2("shake", "bigshake");
        let _ = a.offset_width();
        let _ = a.class_list().add_1(if big { "bigshake" } else { "shake" });
    }
}

pub fn vignette(class: &'static str, ms: u64) {
    if let Some(v) = by_id("vignette") {
        let _ = v.class_list().add_1(class);
        if ms > 0 {
            after(ms, move || {
                let _ = v.class_list().remove_1(class);
            });
        }
    }
}

/// Web Animations API：el.animate(frames, options)。frames 是 [(屬性, 值)] 的陣列
pub fn animate(el: &Element, frames: &[&[(&str, String)]], options: &[(&str, wasm_bindgen::JsValue)]) {
    let arr = js_sys::Array::new();
    for f in frames {
        let o = js_sys::Object::new();
        for (k, v) in f.iter() {
            let _ = js_sys::Reflect::set(&o, &(*k).into(), &v.into());
        }
        arr.push(&o);
    }
    let opts = js_sys::Object::new();
    for (k, v) in options {
        let _ = js_sys::Reflect::set(&opts, &(*k).into(), v);
    }
    if let Ok(f) = js_sys::Reflect::get(el, &"animate".into()) {
        if let Some(f) = f.dyn_ref::<js_sys::Function>() {
            let _ = f.call2(el, &arr, &opts);
        }
    }
}
