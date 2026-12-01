//! 關卡之間：地圖和兩扇門，以及門後的事件房間（遺物寶箱、許願井、流浪書商、巫婆的藥、古卷守衛）。
//! 精靈之泉是一場特殊的戰鬥，在 battle.rs。

use leptos::prelude::{GetUntracked, Update};
use super::game::*;
use crate::components::answer_form::{can_check, empty_response, toggle};
use crate::components::effects::dom::{by_id, center};
use crate::components::effects::particles::{burst, projectile, Point};
use crate::components::effects::sound;
use crate::components::rich_text::{esc, rich_html};
use crate::models::adventure::events::{self, EventKind};
use crate::models::adventure::run::Mistake;
use crate::models::answer_records::Outcome;
use crate::models::clock::now_ms;
use crate::models::question_bank::grading::{grade_review, outcome_of};
use crate::models::question_bank::options_pool::instantiate;
use crate::models::question_bank::QuestionType;
use crate::models::random::shuffle;
use wasm_bindgen::JsCast;
use web_sys::Element;

fn status_bar(g: &Game) -> String {
    let r = g.run();
    let mut s = format!(
        r#"<div class="status"><span>生命 <b>{} / {}</b></span><span style="color:#ffd25a">金幣 <b>{}</b></span><span>攻擊 <b>×{:.2}</b></span>"#,
        r.hp, r.max_hp, r.coins, r.attack_mult
    );
    if r.time_bonus != 0.0 {
        s.push_str(&format!("<span>蓄力時間 <b>{}{} 秒</b></span>", if r.time_bonus > 0.0 { "+" } else { "" }, r.time_bonus));
    }
    for x in &r.relics {
        s.push_str(&format!(r#"<span class="relic">{}</span>"#, esc(x)));
    }
    s.push_str("</div>");
    s
}

fn next_stage_btn(g: &Game) -> String {
    format!(r#"<button class="btn" type="button" data-act="next-stage">前往第 {} 關</button>"#, g.run().stage_idx + 2)
}

fn outcomes(log: &[String]) -> String {
    format!(r#"<div class="outcomes">{}</div>"#, log.iter().map(|x| format!(r#"<div class="outcome">{}</div>"#, rich_html(x, "cimg", false))).collect::<String>())
}

pub fn render_map(g: &mut Game) {
    let here = g.run().stage_idx;
    if g.doors.as_ref().is_none_or(|d| d.0 != here) {
        g.doors = Some((here, events::doors(g.run())));
    }
    let n = g.run().stages.len();
    let mut path = String::new();
    for i in 0..n {
        path.push_str(&format!(
            r#"<div class="node {} {}"><i></i>第 {} 關<span>{}</span></div>"#,
            if i <= here { "done" } else { "" },
            if i == n - 1 { "boss" } else { "" },
            i + 1,
            esc(super::battle::stage_name(g, i))
        ));
        if i < n - 1 {
            path.push_str(r#"<div class="link"></div>"#);
            if i == here {
                path.push_str(r#"<div class="node here"><i></i>你在這裡<span>選一扇門</span></div><div class="link"></div>"#);
            }
        }
    }
    let doors: String = g
        .doors
        .unwrap()
        .1
        .iter()
        .map(|k| format!(r#"<button type="button" class="door" data-act="door" data-ev="{}"><span class="glyph">{}</span><h3>{}</h3><p>{}</p></button>"#, *k as u8, k.glyph(), k.name(), k.description()))
        .collect();
    root_html(&format!(
        r#"<div class="interlude"><div class="inner"><h1>{} 清空了</h1><p class="lead">往上的樓梯前有兩扇門。挑一扇走進去，之後就是下一關。</p><div class="path">{path}</div>{}<div class="doors">{doors}</div></div></div>"#,
        esc(super::battle::stage_name(g, here)),
        status_bar(g)
    ));
}

fn enter_event(g: &mut Game, kind: EventKind) {
    sound::select();
    let ev = match kind {
        EventKind::Spring => return super::battle::start_spring(g),
        EventKind::Chest => Event::Chest { offer: events::chest_offer(), log: vec![], done: false },
        EventKind::Well => Event::Well { log: vec![] },
        EventKind::Shop => Event::Shop { stock: events::shop_stock(), log: vec![] },
        EventKind::Witch => Event::Witch { potions: events::make_potions(g.run()), chosen: None, log: vec![] },
        EventKind::Guard => {
            let Some(gi) = events::next_reading(g.run()) else { return };
            g.run_mut().readings_used.push(gi);
            let v = instantiate(&g.run().readings[gi].variants[0]);
            Event::Guard(Guard {
                group: gi, i: 0, results: vec![], options: shuffle(v.options()), response: empty_response(&v), variant: v, checked: None,
                show_text: true, scroll: 0, started: now_ms(), verdict: None, log: vec![],
            })
        }
    };
    g.event = Some(ev);
    g.screen = Screen::Event;
    render_event(g);
}

fn bottle_svg(i: usize) -> String {
    let c = ["#7fd1a8", "#c08cff", "#ff9a6a"][i % 3];
    format!(r##"<svg class="bottle" viewBox="0 0 54 70"><rect x="20" y="2" width="14" height="12" rx="2" fill="#8a6a3a"/><path d="M18 14h18v10c10 5 14 13 14 22a23 23 0 0 1-46 0c0-9 4-17 14-22z" fill="{c}" opacity=".85" stroke="#1e1b17" stroke-width="2"/><circle cx="20" cy="44" r="4" fill="#fff" opacity=".5"/></svg>"##)
}

pub fn render_event(g: &mut Game) {
    let Some(ev) = g.event.as_ref() else { return };
    if let Event::Guard(_) = ev {
        return render_guard(g);
    }
    let kind = ev.kind();
    let coins = g.run().coins;
    let body = match ev {
        Event::Chest { offer, log, done } => {
            if *done {
                format!(r#"{}<div class="evbtns">{}</div>"#, outcomes(log), next_stage_btn(g))
            } else {
                format!(
                    r#"<div class="picks">{}</div>"#,
                    offer.iter().enumerate().map(|(i, r)| format!(r#"<button type="button" class="pick" data-act="relic" data-i="{i}"><h3>{}</h3><span>{}</span></button>"#, r.name(), r.description())).collect::<String>()
                )
            }
        }
        Event::Well { log } => format!(
            r#"<div class="wellbox"><canvas class="well" id="wellcv" width="240" height="240"></canvas>{}</div>
      <div class="evbtns"><button class="btn" type="button" id="btn-wish" data-act="wish" {}>投 {} 枚金幣許願</button>{}<span class="keys">你有 {coins} 枚金幣</span></div>"#,
            if log.is_empty() { r#"<div class="outcomes"><div class="outcome" style="border-left-color:#3a4058;color:var(--muted)">井底黑得看不見。投一枚試試看？</div></div>"#.to_string() } else { outcomes(log) },
            if coins < events::WISH_COST { "disabled" } else { "" },
            events::WISH_COST,
            next_stage_btn(g)
        ),
        Event::Shop { stock, log } => format!(
            r#"<div class="picks" style="grid-template-columns:repeat(5,1fr)">{}</div>{}<div class="evbtns">{}<span class="keys">你有 {coins} 枚金幣</span></div>"#,
            stock
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    let off = it.sold || coins < it.price;
                    format!(
                        r#"<button type="button" class="pick" data-act="buy" data-i="{i}" {}><h3>{}</h3><span>{}</span><b style="color:#a8821f">{}</b></button>"#,
                        if off { r#"disabled style="opacity:.45""# } else { "" },
                        it.name,
                        it.description,
                        if it.sold { "已購買".to_string() } else { format!("{} 金幣", it.price) }
                    )
                })
                .collect::<String>(),
            if log.is_empty() { String::new() } else { outcomes(log) },
            next_stage_btn(g)
        ),
        Event::Witch { potions, chosen, log } => {
            let done = chosen.is_some();
            let picks: String = potions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    format!(
                        r#"<button type="button" class="pick {} {}" data-act="potion" data-i="{i}" {}>{}<span>{}</span>{}</button>"#,
                        if done { if p.truth { "true" } else { "false" } } else { "" },
                        if *chosen == Some(i) { "chosen" } else { "" },
                        if done { "disabled" } else { "" },
                        bottle_svg(i),
                        rich_html(&p.text, "cimg", false),
                        if done {
                            format!(
                                r#"<span class="verdict">{}{}</span><small style="color:var(--ink-soft)">{}</small>"#,
                                if p.truth { "這句是對的" } else { "這句是錯的" },
                                if *chosen == Some(i) { "・你喝了這瓶" } else { "" },
                                esc(&p.kp_title)
                            )
                        } else {
                            String::new()
                        }
                    )
                })
                .collect();
            format!(
                r#"<div class="picks">{picks}</div>{}"#,
                if done { format!(r#"{}<div class="evbtns">{}</div>"#, outcomes(log), next_stage_btn(g)) } else { r#"<p class="lead">「挑一瓶喝吧，孩子。上面寫的話，有真有假。」</p>"#.into() }
            )
        }
        _ => String::new(),
    };
    root_html(&format!(r#"<div class="interlude"><div class="inner"><h1>{}</h1><p class="lead">{}</p>{}{body}</div></div>"#, kind.name(), kind.description(), status_bar(g)));
    if kind == EventKind::Well {
        draw_well(0.0);
    }
}

fn draw_well(glow: f64) {
    let Some(cv) = by_id("wellcv").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
    let Ok(Some(c)) = cv.get_context("2d") else { return };
    let c: web_sys::CanvasRenderingContext2d = c.dyn_into().unwrap();
    use std::f64::consts::PI;
    c.clear_rect(0.0, 0.0, 240.0, 240.0);
    if let Ok(gr) = c.create_radial_gradient(120.0, 130.0, 10.0, 120.0, 130.0, 100.0) {
        let _ = gr.add_color_stop(0.0, &format!("rgba(255,210,90,{})", 0.15 + glow));
        let _ = gr.add_color_stop(1.0, "rgba(16,19,28,0)");
        c.set_fill_style_canvas_gradient(&gr);
        c.fill_rect(0.0, 0.0, 240.0, 240.0);
    }
    c.set_stroke_style_str("#8a7a5a");
    c.set_line_width(3.0);
    c.begin_path();
    let _ = c.ellipse(120.0, 130.0, 90.0, 34.0, 0.0, 0.0, PI * 2.0);
    c.stroke();
    c.set_fill_style_str("#05070c");
    c.begin_path();
    let _ = c.ellipse(120.0, 130.0, 78.0, 26.0, 0.0, 0.0, PI * 2.0);
    c.fill();
    for i in 0..9 {
        c.set_stroke_style_str("#5a4e3a");
        c.begin_path();
        c.move_to(30.0 + i as f64 * 22.5, 140.0);
        c.line_to(30.0 + i as f64 * 22.5, 200.0);
        c.stroke();
    }
    c.set_stroke_style_str("#8a7a5a");
    c.begin_path();
    c.move_to(30.0, 135.0);
    c.line_to(30.0, 200.0);
    let _ = c.ellipse_with_anticlockwise(120.0, 200.0, 90.0, 30.0, 0.0, PI, 0.0, true);
    c.line_to(210.0, 135.0);
    c.stroke();
}

fn wish(g: &mut Game) {
    if g.run().coins < events::WISH_COST {
        return;
    }
    let Some(cv) = by_id("wellcv") else { return };
    let wc = center(&cv);
    let mut scrolls = std::mem::take(&mut g.scrolls);
    let msg = events::wish(g.run_mut(), &mut scrolls);
    g.scrolls = scrolls;
    if let Some(b) = by_id("btn-wish") {
        let _ = b.set_attribute("disabled", "");
    }
    let id = g.id;
    projectile(Point { x: wc.x + 200.0, y: wc.y - 120.0 }, Point { x: wc.x, y: wc.y + 10.0 }, "#ffd25a", 500.0, 1.0, move || {
        burst(wc.x, wc.y + 10.0, "#ffd25a", 40, 5.0, 4.0);
        draw_well(0.4);
        crate::components::effects::dom::after(500, || draw_well(0.0));
        if msg.contains("知識卷軸") { sound::place() } else if msg.contains("遺物") { sound::win() } else { sound::insight() }
        with(|g| {
            if g.id != id {
                return;
            }
            if let Some(Event::Well { log }) = g.event.as_mut() {
                log.insert(0, msg);
            }
            render_event(g);
        });
    });
}

// ===== 古卷守衛 =====

fn render_guard(g: &mut Game) {
    let Some(Event::Guard(gd)) = g.event.as_ref() else { return };
    let grp = &g.run().readings[gd.group];
    let bank = g.state.bank.get_untracked();
    let Some(p) = bank.as_ref().and_then(|b| b.passages.get(&grp.passage_id)).cloned() else { return };
    let n = grp.variants.len();
    let ok = gd.results.iter().filter(|x| **x).count();
    let seals: String = (0..n)
        .map(|i| {
            let cls = if i < gd.results.len() { if gd.results[i] { "lit" } else { "broken" } } else if i == gd.i && gd.verdict.is_none() { "now" } else { "" };
            format!(r#"<i class="seal {cls}" title="封印 {}"></i>"#, i + 1)
        })
        .collect();
    let ptext: String = p.text.split("\n\n").filter(|x| !x.trim().is_empty()).map(|x| format!("<p>{}</p>", rich_html(x.trim_matches('\n'), "", false))).collect();
    let text = format!(
        r#"<article class="gscroll {}" id="gtext" aria-label="古文"><h3>{}</h3><div class="ptext">{ptext}</div>{}</article>"#,
        if gd.show_text { "" } else { "folded" },
        esc(&p.title),
        if p.source.is_empty() { String::new() } else { format!(r#"<small class="attr">出典：{}</small>"#, esc(&p.source)) }
    );
    let side = if let Some(v) = gd.verdict {
        format!(r#"<div class="gq"><p class="gline">{}</p>{}<div class="evbtns">{}</div></div>"#, v.line(), outcomes(&gd.log), next_stage_btn(g))
    } else {
        let v = &gd.variant;
        let r = &gd.response;
        let ch = gd.checked.as_ref();
        let choices = if v.kind.has_options() {
            let ans = v.answer.keys();
            let btns: String = gd
                .options
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let sel = r.chosen.contains(&o.key);
                    let a = ans.contains(&o.key);
                    let cls = match ch {
                        Some(_) if a && sel => "right",
                        Some(_) if sel => "wrong",
                        Some(_) if a => "missed",
                        Some(_) => "",
                        None if sel => "sel",
                        None => "",
                    };
                    format!(
                        r#"<button type="button" class="rvc {cls}" data-act="gkey" data-key="{}" {}><span class="rk">{}</span><span>{}</span></button>"#,
                        o.key,
                        if ch.is_some() { "disabled" } else { "" },
                        if v.kind == QuestionType::Multi { if sel { "☑".into() } else { "☐".into() } } else { (i + 1).to_string() },
                        rich_html(&o.text, "cimg", false)
                    )
                })
                .collect();
            format!(r#"<div class="rvchoices">{btns}</div>{}"#, if v.kind == QuestionType::Multi { r#"<p class="sub">可以選多個</p>"# } else { "" })
        } else {
            let nb = v.answer.len();
            let blanks: String = v
                .answer
                .blanks()
                .iter()
                .enumerate()
                .map(|(i, alts)| {
                    let right = ch.map(|c| c.per_blank.get(i).copied().unwrap_or(false));
                    format!(
                        r#"<label class="rvb {}"><span>{}</span><input id="gin-{i}" data-input="guard" data-i="{i}" autocomplete="off" value="{}" {}>{}</label>"#,
                        match right { Some(true) => "right", Some(false) => "wrong", None => "" },
                        if nb > 1 { format!("空格 {}", i + 1) } else { "答案".into() },
                        esc(r.blanks.get(i).map(String::as_str).unwrap_or("")),
                        if ch.is_some() { "disabled" } else { "" },
                        if right == Some(false) && !v.unordered { format!("<em>正解：{}</em>", rich_html(alts.first().map(String::as_str).unwrap_or(""), "timg", false)) } else { String::new() }
                    )
                })
                .collect();
            format!(r#"<div class="rvblanks">{blanks}</div>"#)
        };
        let verdict = ch
            .map(|c| {
                let full = c.ratio >= 1.0;
                format!(
                    r#"<div class="rvverdict {}"><b>{}</b>{}{}</div>"#,
                    if full { "ok" } else { "ng" },
                    if full { "封印解開了" } else { "封印裂了一道縫，但沒有打開" },
                    if full { String::new() } else { format!("<div>正解：{}</div>", rich_html(&v.answer_text(), "timg", false)) },
                    v.explanation.as_ref().map(|e| format!(r#"<div class="m">{}</div>"#, rich_html(e, "timg", false))).unwrap_or_default()
                )
            })
            .unwrap_or_default();
        let can = can_check(v, r);
        format!(
            r#"<div class="gq"><div class="m">封印 {} / {n}・{}・不限時間</div><div class="rvq">{}</div>{choices}{verdict}<div class="evbtns">{}</div></div>"#,
            gd.i + 1,
            v.kind.name(),
            rich_html(&v.question, "qimg", true),
            if ch.is_some() {
                format!(r#"<button class="btn" type="button" id="g-next" data-act="gnext">{}</button>"#, if gd.i + 1 < n { "下一道封印" } else { "看守衛怎麼說" })
            } else {
                format!(r#"<button class="btn" type="button" id="g-check" data-act="gcheck" {}>解開封印</button>"#, if can { "" } else { "disabled" })
            }
        )
    };
    let scroll = gd.scroll;
    let lead = if !gd.results.is_empty() || gd.verdict.is_some() { format!("守衛靜靜地看著你。已解開 {ok} / {n} 道封印。") } else { events::GUARD_ENTER.into() };
    root_html(&format!(
        r#"<div class="interlude guard"><div class="inner">
    <div class="ghead"><div><h1>古卷守衛</h1><p class="lead">{lead}</p></div><div class="seals" aria-label="封印">{seals}</div></div>
    {}
    <button type="button" class="btn ghost gtoggle" data-act="gtoggle">{}</button>
    <div class="gsplit">{text}{side}</div></div></div>"#,
        status_bar(g),
        if gd.show_text { "收起古文" } else { "展開古文" }
    ));
    if let Some(t) = by_id("gtext") {
        t.set_scroll_top(scroll);
    }
}

fn guard_check(g: &mut Game) {
    let (kp_id, title, source) = {
        let Some(Event::Guard(gd)) = g.event.as_ref() else { return };
        let grp = &g.run().readings[gd.group];
        (grp.kp_id.clone(), grp.title.clone(), grp.source.clone())
    };
    let Some(Event::Guard(gd)) = g.event.as_mut() else { return };
    if gd.checked.is_some() || !can_check(&gd.variant, &gd.response) {
        return;
    }
    let gr = grade_review(&gd.variant, &gd.response);
    let full = gr.ratio >= 1.0;
    gd.results.push(full);
    let o: Outcome = outcome_of(&gd.variant, gr.ratio);
    let v = gd.variant.clone();
    let ms = now_ms() - gd.started;
    gd.checked = Some(gr);
    g.state.records.update(|r| r.record_answer(&kp_id, &v.id, v.kind, o, false, ms));
    if !full {
        g.run_mut().mistakes.push(Mistake { variant_id: v.id.clone(), title, question: v.question.clone(), answer_text: v.answer_text(), explanation: v.explanation.clone(), source, timeout: false });
    }
    if full { sound::place() } else { sound::enemy_hit() }
    render_guard(g);
}

fn guard_next(g: &mut Game) {
    let n = {
        let Some(Event::Guard(gd)) = g.event.as_ref() else { return };
        if gd.checked.is_none() {
            return;
        }
        g.run().readings[gd.group].variants.len()
    };
    let next_variant = {
        let Some(Event::Guard(gd)) = g.event.as_ref() else { return };
        g.run().readings[gd.group].variants.get(gd.i + 1).cloned()
    };
    let ok = {
        let Some(Event::Guard(gd)) = g.event.as_mut() else { return };
        gd.i += 1;
        gd.checked = None;
        gd.started = now_ms();
        if let Some(v) = &next_variant {
            let v = instantiate(v);
            gd.options = shuffle(v.options());
            gd.response = empty_response(&v);
            gd.variant = v;
        }
        gd.results.iter().filter(|x| **x).count()
    };
    if next_variant.is_none() {
        let (verdict, msg) = events::guard_reward(g.run_mut(), ok, n);
        match verdict {
            events::GuardVerdict::All => sound::win(),
            events::GuardVerdict::Half => sound::insight(),
            events::GuardVerdict::Fail => {}
        }
        if let Some(Event::Guard(gd)) = g.event.as_mut() {
            gd.verdict = Some(verdict);
            gd.log = vec![msg];
        }
    }
    render_guard(g);
}

// ===== 事件分派 =====

pub fn on_act(g: &mut Game, act: &str, el: &Element) {
    let i: usize = el.get_attribute("data-i").and_then(|s| s.parse().ok()).unwrap_or(0);
    match act {
        "door" => {
            let k = el.get_attribute("data-ev").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
            let kinds = [EventKind::Spring, EventKind::Chest, EventKind::Well, EventKind::Shop, EventKind::Witch, EventKind::Guard];
            if let Some(kind) = kinds.into_iter().find(|x| *x as u8 == k) {
                enter_event(g, kind);
            }
        }
        "next-stage" => {
            g.event = None;
            let next = g.run().stage_idx + 1;
            super::start_stage(g, next, None);
        }
        "relic" => {
            let r = match g.event.as_ref() {
                Some(Event::Chest { offer, done: false, .. }) => offer.get(i).copied(),
                _ => None,
            };
            if let Some(r) = r {
                r.apply(g.run_mut());
                if let Some(Event::Chest { log, done, .. }) = g.event.as_mut() {
                    *done = true;
                    log.push(format!("你拿起了**{}**：{}。", r.name(), r.description()));
                }
                sound::win();
                render_event(g);
            }
        }
        "buy" => {
            let Some(Event::Shop { stock, .. }) = g.event.as_mut() else { return };
            let mut item = stock[i].clone();
            let mut run = g.run.take().unwrap();
            let ok = events::buy(&mut run, &mut item);
            g.run = Some(run);
            if let Some(Event::Shop { stock, log }) = g.event.as_mut() {
                if ok {
                    log.insert(0, format!("買下**{}**：{}。", item.name, item.description));
                    stock[i] = item;
                    sound::place();
                }
            }
            render_event(g);
        }
        "potion" => {
            let potions = match g.event.as_ref() {
                Some(Event::Witch { potions, chosen: None, .. }) => potions.clone(),
                _ => return,
            };
            let msg = events::drink(g.run_mut(), &potions, i);
            let truth = potions[i].truth;
            if let Some(Event::Witch { chosen, log, .. }) = g.event.as_mut() {
                *chosen = Some(i);
                log.push(msg);
            }
            if truth { sound::win() } else { sound::enemy_hit() }
            render_event(g);
        }
        "wish" => wish(g),
        "gtoggle" => {
            if let Some(Event::Guard(gd)) = g.event.as_mut() {
                gd.show_text = !gd.show_text;
                gd.scroll = by_id("gtext").map(|t| t.scroll_top()).unwrap_or(0);
            }
            render_guard(g);
        }
        "gkey" => {
            let Some(Event::Guard(gd)) = g.event.as_mut() else { return };
            if gd.checked.is_some() {
                return;
            }
            gd.scroll = by_id("gtext").map(|t| t.scroll_top()).unwrap_or(0);
            let key = el.get_attribute("data-key").unwrap_or_default();
            let v = gd.variant.clone();
            toggle(&v, &mut gd.response, &key);
            render_guard(g);
        }
        "gcheck" => {
            if let Some(Event::Guard(gd)) = g.event.as_mut() {
                gd.scroll = by_id("gtext").map(|t| t.scroll_top()).unwrap_or(0);
            }
            guard_check(g)
        }
        "gnext" => {
            if let Some(Event::Guard(gd)) = g.event.as_mut() {
                gd.scroll = by_id("gtext").map(|t| t.scroll_top()).unwrap_or(0);
            }
            guard_next(g)
        }
        _ => {}
    }
}

pub fn on_input(g: &mut Game, kind: &str, i: usize, val: String) {
    if kind != "guard" {
        return;
    }
    let Some(Event::Guard(gd)) = g.event.as_mut() else { return };
    if let Some(x) = gd.response.blanks.get_mut(i) {
        *x = val;
    }
    let can = can_check(&gd.variant, &gd.response);
    if let Some(b) = by_id("g-check") {
        let _ = if can { b.remove_attribute("disabled") } else { b.set_attribute("disabled", "") };
    }
}

pub fn on_key(g: &mut Game, e: &web_sys::KeyboardEvent, input: Option<&web_sys::HtmlInputElement>) {
    if e.key() != "Enter" {
        return;
    }
    if input.is_some_and(|i| i.get_attribute("data-input").as_deref() == Some("guard")) {
        let ready = matches!(g.event.as_ref(), Some(Event::Guard(gd)) if can_check(&gd.variant, &gd.response));
        if ready {
            e.prevent_default();
            if let Some(Event::Guard(gd)) = g.event.as_mut() {
                gd.scroll = by_id("gtext").map(|t| t.scroll_top()).unwrap_or(0);
            }
            guard_check(g);
        }
    }
}
