//! 題目裡用 ![說明](img:代號) 標出的圖片：列出缺哪些、讓使用者上傳。

use crate::app::app_state;
use crate::models::question_bank::text_format::image_refs;
use leptos::prelude::*;
use std::collections::BTreeMap;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// 上傳的圖片：SVG 原樣保留；其他格式寬高超過 1200 像素或大於 300 KB 就縮小
async fn image_to_data_url(file: web_sys::File) -> Option<String> {
    let reader = web_sys::FileReader::new().ok()?;
    let done = js_sys::Promise::new(&mut |res, _rej| {
        let r2 = reader.clone();
        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = res.call1(&wasm_bindgen::JsValue::NULL, &r2.result().unwrap_or_default());
        });
        reader.set_onloadend(Some(cb.unchecked_ref()));
    });
    reader.read_as_data_url(&file).ok()?;
    let url = JsFuture::from(done).await.ok()?.as_string()?;
    if !url.starts_with("data:image/") {
        return None;
    }
    let small = file.size() < 300_000.0;
    if url.starts_with("data:image/svg+xml") || (small && ["png", "jpeg", "jpg", "gif", "webp"].iter().any(|t| url.starts_with(&format!("data:image/{t}")))) {
        return Some(url.replacen("data:image/jpg", "data:image/jpeg", 1));
    }
    let img = web_sys::HtmlImageElement::new().ok()?;
    let loaded = js_sys::Promise::new(&mut |res, rej| {
        img.set_onload(Some(res.unchecked_ref()));
        img.set_onerror(Some(rej.unchecked_ref()));
    });
    img.set_src(&url);
    JsFuture::from(loaded).await.ok()?;
    let (w, h) = (img.natural_width() as f64, img.natural_height() as f64);
    let k = (1200.0 / w.max(h)).min(1.0);
    let doc = web_sys::window()?.document()?;
    let cv: web_sys::HtmlCanvasElement = doc.create_element("canvas").ok()?.dyn_into().ok()?;
    cv.set_width((w * k).round() as u32);
    cv.set_height((h * k).round() as u32);
    let cx: web_sys::CanvasRenderingContext2d = cv.get_context("2d").ok()??.dyn_into().ok()?;
    cx.set_fill_style_str("#fff");
    cx.fill_rect(0.0, 0.0, cv.width() as f64, cv.height() as f64);
    cx.draw_image_with_html_image_element_and_dw_and_dh(&img, 0.0, 0.0, cv.width() as f64, cv.height() as f64).ok()?;
    let kind = if file.type_() == "image/png" { "image/png" } else { "image/jpeg" };
    cv.to_data_url_with_type_and_encoder_options(kind, &wasm_bindgen::JsValue::from_f64(0.85)).ok()
}

#[component]
pub fn ImageManager() -> impl IntoView {
    let state = app_state();
    let error = RwSignal::new(None::<String>);
    let upload = move |id: String, ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
        leptos::task::spawn_local(async move {
            match image_to_data_url(file).await {
                Some(url) => {
                    error.set(None);
                    state.bank.update(|b| {
                        if let Some(b) = b {
                            b.images.insert(id, url);
                        }
                    });
                }
                None => error.set(Some(id)),
            }
        });
    };
    move || {
        let b = state.bank.get()?;
        let mut refs: BTreeMap<String, usize> = BTreeMap::new();
        for (_, v) in b.all_variants() {
            for r in v.strings().into_iter().flat_map(image_refs) {
                if let Some(id) = r.strip_prefix("img:") {
                    *refs.entry(id.to_string()).or_default() += 1;
                }
            }
        }
        if refs.is_empty() {
            return None;
        }
        let missing = refs.keys().filter(|id| !b.images.contains_key(*id)).count();
        let mut rows: Vec<(String, usize)> = refs.into_iter().collect();
        rows.sort_by_key(|(id, _)| b.images.contains_key(id));
        let total = rows.len();
        Some(view! {
            <div>
                <h2>{format!("圖片（{} / {total} 張已上傳）", total - missing)}</h2>
                <p class="sub" style="margin-bottom:8px">"題庫裡用 ![說明](img:代號) 標出的圖片。缺圖的題目不會出題，上傳後就會出現。"</p>
                {rows.into_iter().map(|(id, n)| {
                    let have = b.images.contains_key(&id);
                    let id2 = id.clone();
                    let id3 = id.clone();
                    view! {
                        <div class="imgrow">
                            <div style="display:grid;gap:4px">
                                <b>{id.clone()}</b>
                                <span class="st" class:ok=have class:miss=!have>
                                    {move || if error.get().as_ref() == Some(&id3) { "這個檔案讀不出來，請換成 PNG、JPG、GIF、WebP 或 SVG".to_string() }
                                        else { format!("{}・用在 {n} 處", if have { "已上傳" } else { "缺少" }) }}
                                </span>
                                <input type="file" accept="image/*" aria-label=format!("上傳圖片 {id}") on:change=move |ev| upload(id2.clone(), ev)/>
                            </div>
                            {b.images.get(&id).map(|src| view! { <img src=src.clone() alt=id.clone()/> })}
                        </div>
                    }
                }).collect_view()}
            </div>
        })
    }
}
