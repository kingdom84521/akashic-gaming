//! 複習熱力圖：圓環（內圈是知識點、外圈是每一題）和關係圖（知識點之間的關係畫成漸層）。
//! 滑鼠移上去看細節，點一下固定，點圖外取消。整頁不用捲動，圖的大小跟著視窗固定。

use crate::app::app_state;
use crate::components::effects::dom::{after, by_id};
use crate::components::empty_bank::EmptyBank;
use crate::components::rich_text::rich;
use crate::models::answer_records::heatmap::*;
use crate::pages::answer_history::{dots, fmt_time};
use leptos::prelude::*;
use std::f64::consts::{PI, TAU};
use wasm_bindgen::{Clamped, JsCast};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Ring,
    Graph,
}

/// 目前看的是哪個知識點（第幾個）、哪一題
#[derive(Clone, PartialEq)]
struct Focus {
    kp: usize,
    variant: Option<String>,
}

fn arc_path(cx: f64, cy: f64, r0: f64, r1: f64, a0: f64, a1: f64) -> String {
    let p = |r: f64, a: f64| format!("{:.2},{:.2}", cx + r * a.sin(), cy - r * a.cos());
    let big = if a1 - a0 > PI { 1 } else { 0 };
    format!("M{}A{r1},{r1} 0 {big} 1 {}L{}A{r0},{r0} 0 {big} 0 {}Z", p(r1, a0), p(r1, a1), p(r0, a1), p(r0, a0))
}

fn is_touch() -> bool {
    web_sys::window().and_then(|w| w.match_media("(hover: none)").ok().flatten()).is_some_and(|m| m.matches())
}

/// 圖的大小：取格子的寬高較小的一邊，視窗大小改變才重算（不會因為內容變化而跳動）
fn fit_ring() {
    let (Some(c), Some(r)) = (by_id("ringcell"), by_id("ring")) else { return };
    let sz = 160.max(c.client_width().min(c.client_height()));
    let _ = r.style().set_property("width", &format!("{sz}px"));
    let _ = r.style().set_property("height", &format!("{sz}px"));
}

fn draw_field(field: &[Option<f64>], g: usize, ramp: &[&str], cover: Option<&[Option<f64>]>) {
    let Some(cv) = by_id("relcv").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
    let doc = web_sys::window().unwrap().document().unwrap();
    let off: web_sys::HtmlCanvasElement = doc.create_element("canvas").unwrap().dyn_into().unwrap();
    off.set_width(g as u32);
    off.set_height(g as u32);
    let mut data = vec![0u8; g * g * 4];
    for (c, v) in field.iter().enumerate() {
        let Some(v) = v else { continue };
        let mut col = ramp_at(ramp, *v);
        if let Some(cov) = cover {
            col = mix(NONE_COLOR, &col, cov[c].unwrap_or(0.0));
        }
        for j in 0..3 {
            data[c * 4 + j] = u8::from_str_radix(&col[1 + j * 2..3 + j * 2], 16).unwrap_or(0);
        }
        data[c * 4 + 3] = 255;
    }
    let ctx: web_sys::CanvasRenderingContext2d = off.get_context("2d").unwrap().unwrap().dyn_into().unwrap();
    if let Ok(img) = web_sys::ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), g as u32, g as u32) {
        let _ = ctx.put_image_data(&img, 0.0, 0.0);
    }
    let gx: web_sys::CanvasRenderingContext2d = cv.get_context("2d").unwrap().unwrap().dyn_into().unwrap();
    let (w, h) = (cv.width() as f64, cv.height() as f64);
    gx.clear_rect(0.0, 0.0, w, h);
    gx.save();
    gx.begin_path();
    let _ = gx.arc(w / 2.0, h / 2.0, w / 2.0 - 1.0, 0.0, TAU);
    gx.clip();
    gx.set_image_smoothing_enabled(true);
    let _ = gx.draw_image_with_html_canvas_element_and_dw_and_dh(&off, 0.0, 0.0, w, h);
    gx.restore();
}

#[component]
pub fn ReviewHeatmapPage() -> impl IntoView {
    let state = app_state();
    let view_kind = RwSignal::new(View::Ring);
    let color_by = RwSignal::new(ColorBy::Count);
    let focus = RwSignal::new(None::<Focus>);
    let pinned = RwSignal::new(false);
    let touch = is_touch();

    let resize = window_event_listener(leptos::ev::resize, move |_| fit_ring());
    on_cleanup(move || resize.remove());

    // 關係圖的位置只跟題庫有關，題庫沒變就不重算
    let layout = Memo::new(move |_| {
        state.bank.with(|b| {
            let b = b.as_ref()?;
            let ids: Vec<String> = b.knowledge_points.iter().filter(|k| k.variants.iter().any(|v| !v.unverified)).map(|k| k.id.clone()).collect();
            let w = relation_strengths(&ids, &b.relations);
            Some((relation_layout(&w), w))
        })
    });

    move || {
        let Some(bank) = state.bank.get() else { return view! { <EmptyBank title="複習熱力圖"/> }.into_any() };
        let records = state.records.get();
        let by = color_by.get();
        let graph = view_kind.get() == View::Graph;
        let kps: Vec<_> = bank.knowledge_points.iter().map(|k| (k.clone(), kp_summary(k, &records))).filter(|(_, a)| !a.variants.is_empty()).collect();
        let all: usize = kps.iter().map(|(_, a)| a.variants.len()).sum();
        let seen: usize = kps.iter().map(|(_, a)| a.done).sum();
        let max = kps.iter().flat_map(|(_, a)| a.variants.iter().filter_map(|v| records.q.get(&v.id).map(|q| q.n))).max().unwrap_or(1).max(1);
        let kps = StoredValue::new(kps);
        let records = StoredValue::new(records);
        let no_relations = bank.relations.is_empty();

        let seg_class = move |base: &'static str, kp: usize, vid: Option<String>| {
            move || {
                let f = focus.get();
                let mut c = String::from(base);
                if let Some(f) = f {
                    if f.kp != kp {
                        c.push_str(" dim");
                    }
                    if f.kp == kp && f.variant == vid {
                        c.push_str(" on");
                        if pinned.get() {
                            c.push_str(" pin");
                        }
                    }
                }
                c
            }
        };
        let enter = move |f: Focus| {
            if !pinned.get_untracked() {
                focus.set(Some(f));
            }
        };
        let pin = move |f: Focus| {
            pinned.set(true);
            focus.set(Some(f));
        };
        let idle = move || {
            pinned.set(false);
            focus.set(None);
        };

        // 圓環
        let ring = move || {
            let n = kps.with_value(Vec::len);
            let pad = if n > 1 { 0.012 } else { 0.0 };
            let span = TAU - pad * n as f64;
            let (c, r0, r1, r2, r3) = (300.0, 92.0, 168.0, 176.0, 286.0);
            let mut a = 0.0;
            let mut paths = vec![];
            kps.with_value(|kps| {
                for (ki, (_, s)) in kps.iter().enumerate() {
                    let w = span * s.variants.len() as f64 / all as f64;
                    let (a0, a1) = (a, a + w);
                    let f = Focus { kp: ki, variant: None };
                    let (f1, f2) = (f.clone(), f);
                    paths.push(view! {
                        <path class=seg_class("seg kp", ki, None) d=arc_path(c, c, r0, r1, a0, a1) fill=kp_color(s, by, max)
                            on:mouseenter=move |_| enter(f1.clone()) on:click=move |e| { e.stop_propagation(); pin(f2.clone()) }/>
                    }.into_any());
                    let vw = w / s.variants.len() as f64;
                    for (vi, v) in s.variants.iter().enumerate() {
                        let f = Focus { kp: ki, variant: Some(v.id.clone()) };
                        let (f1, f2) = (f.clone(), f);
                        let color = records.with_value(|r| question_color(r.q.get(&v.id), by, max));
                        paths.push(view! {
                            <path class=seg_class("seg q", ki, Some(v.id.clone())) d=arc_path(c, c, r2, r3, a0 + vi as f64 * vw, a0 + (vi + 1) as f64 * vw) fill=color
                                on:mouseenter=move |_| enter(f1.clone()) on:click=move |e| { e.stop_propagation(); pin(f2.clone()) }/>
                        }.into_any());
                    }
                    a = a1 + pad;
                }
            });
            view! {
                <svg viewBox="0 0 600 600" role="img" aria-label="複習熱力圖：內圈是知識點，外圈是每一題"
                    on:mouseleave=move |_| if !touch && !pinned.get_untracked() { idle() }>
                    {paths}
                </svg>
            }
        };

        // 關係圖
        let rel_graph = move || {
            let Some((pos, w)) = layout.get() else { return ().into_any() };
            if no_relations {
                return view! { <div class="relnone">"這個題庫沒有 relations（知識點之間的關係），沒辦法畫關係圖。"<br/>"用題庫頁的 prompt 重新產生題庫時，AI 會一起列出關係。"</div> }.into_any();
            }
            let n = pos.len();
            let pos2 = pos.clone();
            let w2 = w.clone();
            let hollow = move |ki: usize| kps.with_value(|k| k.get(ki).is_some_and(|(_, s)| if by == ColorBy::Rate { s.rate.is_none() } else { s.n == 0 }));
            let nodes = (0..n).map(|ki| {
                let (x, y) = (300.0 + pos[ki].0 * 300.0, 300.0 + pos[ki].1 * 300.0);
                let w = w.clone();
                let cls = move || {
                    let f = focus.get();
                    let mut c = String::from("seg kp node");
                    if hollow(ki) { c.push_str(" hollow"); }
                    if let Some(f) = f {
                        if f.kp == ki { c.push_str(" on"); if pinned.get() { c.push_str(" pin"); } }
                        else if w[f.kp][ki] > 0.0 { c.push_str(" rel"); }
                        else { c.push_str(" dim"); }
                    }
                    c
                };
                view! { <circle class=cls data-kp=ki cx=format!("{x:.1}") cy=format!("{y:.1}") r={if n > 60 { "5.5" } else { "7" }}/> }
            }).collect_view();
            let edges = move || {
                let Some(f) = focus.get() else { return vec![] };
                let ki = f.kp;
                let mut rel: Vec<(usize, f64)> = (0..n).filter(|&j| j != ki && w2[ki][j] > 0.0).map(|j| (j, w2[ki][j])).collect();
                rel.sort_by(|a, b| b.1.total_cmp(&a.1));
                rel.into_iter().map(|(j, s)| view! {
                    <line class="reledge" x1=300.0 + pos2[ki].0 * 300.0 y1=300.0 + pos2[ki].1 * 300.0 x2=300.0 + pos2[j].0 * 300.0 y2=300.0 + pos2[j].1 * 300.0
                        style=format!("stroke-width:{:.2};opacity:{:.2}", 0.6 + s * 4.0, 0.35 + s * 0.6)/>
                }).collect::<Vec<_>>()
            };
            let pos3 = pos.clone();
            let nearest = move |e: &web_sys::MouseEvent| -> Option<usize> {
                let svg = e.current_target()?.dyn_into::<web_sys::Element>().ok()?;
                let r = svg.get_bounding_client_rect();
                let x = (e.client_x() as f64 - r.left()) / r.width() * 600.0;
                let y = (e.client_y() as f64 - r.top()) / r.height() * 600.0;
                if (x - 300.0).powi(2) + (y - 300.0).powi(2) > 300.0 * 300.0 {
                    return None;
                }
                (0..pos3.len()).min_by(|&a, &b| {
                    let d = |i: usize| (300.0 + pos3[i].0 * 300.0 - x).powi(2) + (300.0 + pos3[i].1 * 300.0 - y).powi(2);
                    d(a).total_cmp(&d(b))
                })
            };
            let nearest2 = nearest.clone();
            view! {
                <canvas id="relcv" width="600" height="600"></canvas>
                <svg viewBox="0 0 600 600" role="img" aria-label="知識點關係圖：點是知識點，顏色漸層越平滑表示關係越強"
                    on:mousemove=move |e| {
                        if touch || pinned.get_untracked() { return; }
                        match nearest(&e) {
                            Some(k) => if focus.get_untracked().map(|f| f.kp) != Some(k) { focus.set(Some(Focus { kp: k, variant: None })) },
                            None => if focus.get_untracked().is_some() { idle() },
                        }
                    }
                    on:mouseleave=move |_| if !touch && !pinned.get_untracked() { idle() }
                    on:click=move |e| {
                        e.stop_propagation();
                        match nearest2(&e) { Some(k) => pin(Focus { kp: k, variant: None }), None => idle() }
                    }>
                    <circle cx="300" cy="300" r="299" class="reledge-rim"/>
                    <circle cx="300" cy="300" r="200" class="relguide"/>
                    <circle cx="300" cy="300" r="100" class="relguide"/>
                    <g>{edges}</g>
                    {nodes}
                </svg>
            }
            .into_any()
        };

        // 畫漸層場（canvas 掛上畫面之後）
        if graph && !no_relations {
            if let Some((pos, w)) = layout.get_untracked() {
                let vals: Vec<Option<f64>> = kps.with_value(|k| k.iter().map(|(_, s)| match by {
                    ColorBy::Count => Some(if s.n > 0 { s.avg } else { 0.0 }),
                    ColorBy::Rate => s.rate,
                }).collect());
                let mx = vals.iter().flatten().cloned().fold(1e-6, f64::max);
                let norm: Vec<Option<f64>> = vals.iter().map(|v| v.map(|x| if by == ColorBy::Count { x / mx } else { x })).collect();
                after(0, move || {
                    const G: usize = 200;
                    let field = relation_field(&pos, &w, &norm, G);
                    if by == ColorBy::Count {
                        let mut ramp = vec![NONE_COLOR];
                        ramp.extend(RAMP_COUNT);
                        draw_field(&field, G, &ramp, None);
                    } else {
                        // 正確率模式：另外算「答過的程度」（答過 1、沒答過 0），沒答過的地方維持未複習的顏色
                        let cover = relation_field(&pos, &w, &norm.iter().map(|v| Some(if v.is_some() { 1.0 } else { 0.0 })).collect::<Vec<_>>(), G);
                        draw_field(&field, G, &RAMP_RATE, Some(&cover));
                    }
                });
            }
        }
        after(0, fit_ring);

        let hub = move || {
            let f = focus.get();
            match f {
                None => view! { <small>"複習比率"</small><b>{format!("{}%", if all > 0 { (seen as f64 / all as f64 * 100.0).round() } else { 0.0 })}</b><small>{format!("{seen} / {all} 題")}</small> }.into_any(),
                Some(f) => kps.with_value(|k| {
                    let (kp, s) = &k[f.kp];
                    match &f.variant {
                        Some(vid) => {
                            let q = records.with_value(|r| r.q.get(vid).cloned());
                            let idx = s.variants.iter().position(|v| &v.id == vid).unwrap_or(0) + 1;
                            view! {
                                <small>{kp.title.clone()}</small>
                                <b>{q.as_ref().map(|q| format!("{} 次", q.n)).unwrap_or_else(|| "未複習".into())}</b>
                                <small>{q.as_ref().map(|q| format!("正確率 {}%", (q.correct_rate().unwrap_or(0.0) * 100.0).round())).unwrap_or_else(|| format!("問法 {idx}"))}</small>
                            }.into_any()
                        }
                        None => view! { <small>{kp.title.clone()}</small><b>{format!("{} / {}", s.done, s.variants.len())}</b><small>"題複習過"</small> }.into_any(),
                    }
                }),
            }
        };

        let detail = move || {
            let pin_mark = move || pinned.get().then(|| view! { <span class="pinmark">"已固定"</span> });
            match focus.get() {
                None => view! { <span class="m">{match (graph, touch) {
                    (true, true) => "點一下圖上的位置，看最靠近的知識點和它的關係；點圖外取消。",
                    (true, false) => "把滑鼠移到圖上，會顯示最靠近的知識點和它的關係。點一下可以固定，點圖外取消固定。",
                    (false, true) => "點一下圓環上的區塊，看它代表哪個知識點、哪一題；點外面取消。",
                    (false, false) => "把滑鼠移到圓環上的區塊，看它代表哪個知識點、哪一題。點一下可以固定，點外面取消固定。",
                }}</span> }.into_any(),
                Some(f) => kps.with_value(|k| {
                    let (kp, s) = &k[f.kp];
                    let src = if kp.source.is_empty() { String::new() } else { format!("・{}", kp.source) };
                    match &f.variant {
                        Some(vid) => {
                            let v = s.variants.iter().find(|v| &v.id == vid).cloned().unwrap();
                            let idx = s.variants.iter().position(|x| x.id == v.id).unwrap_or(0) + 1;
                            let q = records.with_value(|r| r.q.get(vid).cloned());
                            view! {
                                <div><b>{kp.title.clone()}</b><span class="m">{format!("{src}・問法 {idx}・{}", v.kind.name())}</span>{pin_mark}</div>
                                <div>{rich(&v.question, "timg", false)}</div>
                                {match q {
                                    Some(q) => view! {
                                        <div class="m">{format!("複習 {} 次：答對 {}・答錯 {}{}・最後作答 {}", q.n, q.full, q.fail + q.timeout,
                                            if q.partial > 0 { format!("・部分對 {}", q.partial) } else { String::new() }, fmt_time(q.last_at))}</div>
                                        <div>{dots(Some(&q))}</div>
                                    }.into_any(),
                                    None => view! { <div class="m">"還沒有複習過"</div> }.into_any(),
                                }}
                            }.into_any()
                        }
                        None => {
                            let rel = graph.then(|| layout.with(|l| l.as_ref().map(|(_, w)| {
                                let mut r: Vec<(usize, f64)> = (0..w.len()).filter(|&j| j != f.kp && w[f.kp][j] > 0.0).map(|j| (j, w[f.kp][j])).collect();
                                r.sort_by(|a, b| b.1.total_cmp(&a.1));
                                if r.is_empty() { "題庫裡沒有列出和它有關係的知識點".to_string() }
                                else { format!("有關係的知識點（由強到弱）：{}", r.iter().map(|(j, _)| k[*j].0.title.clone()).collect::<Vec<_>>().join("、")) }
                            }))).flatten();
                            view! {
                                <div><b>{kp.title.clone()}</b><span class="m">{src}</span>{pin_mark}</div>
                                <div class="m">{format!("{} 題中複習過 {} 題・共作答 {} 次・平均每題 {:.1} 次{}", s.variants.len(), s.done, s.n, s.avg,
                                    s.rate.map(|r| format!("・正確率 {}%", (r * 100.0).round())).unwrap_or_default())}</div>
                                {rel.map(|t| view! { <div class="m">{t}</div> })}
                            }.into_any()
                        }
                    }
                }),
            }
        };

        let ramp = if by == ColorBy::Count { RAMP_COUNT } else { RAMP_RATE };
        let toggle_btn = move |label: &'static str, on: bool, f: Box<dyn Fn() + Send + Sync>| {
            view! { <button type="button" class:on=on on:click=move |_| { idle(); f() }>{label}</button> }
        };
        view! {
            <div class="screen hmscreen" on:click=move |e| {
                if !pinned.get_untracked() { return; }
                let inside = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|el| el.closest(".seg, .toggle, .hmdetail, .relring svg").ok().flatten().is_some());
                if !inside { idle() }
            }>
                <div class="page hmpage">
                    <div class="hmhead">
                        <h1>"複習熱力圖"</h1>
                        <div class="hmtoggles">
                            <div class="toggle" role="group" aria-label="檢視方式">
                                {toggle_btn("圓環", !graph, Box::new(move || view_kind.set(View::Ring)))}
                                {toggle_btn("關係圖", graph, Box::new(move || view_kind.set(View::Graph)))}
                            </div>
                            <div class="toggle" role="group" aria-label="顏色依據">
                                {toggle_btn("複習次數", by == ColorBy::Count, Box::new(move || color_by.set(ColorBy::Count)))}
                                {toggle_btn("正確率", by == ColorBy::Rate, Box::new(move || color_by.set(ColorBy::Rate)))}
                            </div>
                        </div>
                    </div>
                    <div class="ringcell" id="ringcell">
                        <div class={if graph { "ring relring" } else { "ring" }} id="ring">
                            {if graph { rel_graph().into_any() } else { ring().into_any() }}
                            <div class="hub" hidden=graph>{hub}</div>
                        </div>
                    </div>
                    <div class="hmside">
                        <div class="legend hmlegend">
                            <span class="ramp"><i style=format!("background:{NONE_COLOR}")></i></span><span>"未複習"</span>
                            <span class="gradbar" style=format!("background:linear-gradient(90deg,{})", ramp.join(","))></span>
                            <span>{if by == ColorBy::Count { "顏色越亮代表複習的越多次" } else { "顏色越亮代表正確率越高" }}</span>
                        </div>
                        <div class="hmdetail">{detail}</div>
                    </div>
                </div>
            </div>
        }
        .into_any()
    }
}
