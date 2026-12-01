//! 戰鬥：每一招的流程（出招 → 蓄力計時 → 作答 → 攻擊或被打 → 結果）、畫面、技能。

use leptos::prelude::{GetUntracked, Set};
use super::game::*;
use super::overlays::{self, coach};
use crate::components::effects::dom::*;
use crate::components::effects::particles::{beam, burst, now, projectile, ring, slash, Point};
use crate::components::effects::sound;
use crate::components::monsters::{magic_circle, sigil, spirit, Kind};
use crate::components::rich_text::{esc, rich_html};
use crate::models::adventure::rules::*;
use crate::models::adventure::run::{EndReason, MonsterStatus, NextStep, Turn};
use crate::models::adventure::{events, story};
use crate::models::answer_records::difficulty::stars;
use crate::models::answer_records::Outcome;
use crate::models::question_bank::grading::{grade, norm};
use crate::models::question_bank::{Origin, QuestionType};
use crate::models::random::{pick, shuffle};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

fn mon_el(id: &str) -> Option<HtmlElement> {
    query(&format!(r#".monster[data-id="{id}"]"#))
}

fn body_center(id: &str) -> Point {
    match mon_el(id).and_then(|e| e.query_selector(".body").ok().flatten()) {
        Some(b) => center(&b),
        None => Point { x: viewport().0 / 2.0, y: 160.0 },
    }
}

pub fn stage_name(g: &Game, i: usize) -> &'static str {
    story::stage(i, i + 1 == g.run().stages.len()).name
}

// ===== 畫面 =====

pub fn render_arena(g: &mut Game) {
    root_html(&format!(
        r#"<div class="stagewrap" id="stagewrap"><div class="arena" id="arena">
    <div class="stageinfo"><span id="stat-wave"></span><span id="stat-dex"></span></div>
    <button class="pausebtn" type="button" id="btn-pause" data-act="pause" title="暫停（P）" aria-label="暫停"><i></i><i></i><b></b></button>
    <div class="bosshp" id="bosshp"><div class="lbl"><span id="boss-name"></span><span id="boss-num"></span></div><div class="track"><div class="fill" id="boss-fill"></div></div></div>
    <div class="field" id="field"></div>
    <div class="cast" id="castpanel"></div>
    <div class="handzone"><div class="hand" id="hand"></div>
      <div class="dock">
        <div class="player"><div class="hearts" id="hearts"></div><div class="coins" id="coins"></div><div class="streak" id="streak"></div></div>
        <div class="actions" id="actions"></div>
        <div class="skills"><div class="energy" title="氣"><i id="energy"></i></div>
          <button class="skill" type="button" id="sk-insight" data-act="insight"><b>洞察</b>Q・燒掉一個錯誤選項</button>
          <button class="skill" type="button" id="sk-freeze" data-act="freeze"><b>時停</b>W・停止蓄力 {} 秒</button></div>
      </div></div></div></div>"#,
        FREEZE_SEC
    ));
    fit_stage();
    update_pause_btn(g);
    update_dock(g);
}

/// 戰鬥畫面固定比例（電腦 1360×840、手機直式 480×940），整個縮放塞進視窗
pub fn fit_stage() {
    let (Some(w), Some(a)) = (by_id("stagewrap"), by_id("arena")) else { return };
    let (cw, ch) = (w.client_width() as f64, w.client_height() as f64);
    if ch <= 0.0 {
        return;
    }
    let portrait = cw / ch < 0.9;
    let (bw, bh) = if portrait { (480.0, 940.0) } else { (1360.0, 840.0) };
    let _ = if portrait { a.class_list().add_1("portrait") } else { a.class_list().remove_1("portrait") };
    let s = a.style();
    let _ = s.set_property("width", &format!("{bw}px"));
    let _ = s.set_property("height", &format!("{bh}px"));
    let _ = s.set_property("margin", &format!("{}px 0 0 {}px", -bh / 2.0, -bw / 2.0));
    let k = (cw / bw).min(ch / bh).max(0.3);
    let _ = s.set_property("--k", &format!("{k:.4}"));
}

pub fn stage_scale() -> f64 {
    by_id("arena").and_then(|a| a.style().get_property_value("--k").ok()).and_then(|v| v.parse().ok()).unwrap_or(1.0)
}

pub fn render_field(g: &Game, entering: &[String]) {
    let run = g.run();
    let html: String = run
        .field
        .iter()
        .map(|id| {
            let m = run.monster(id);
            let kind = if m.boss { Kind::Boss } else if m.elite { Kind::Elite } else { Kind::Normal };
            let hp = if m.boss {
                String::new()
            } else {
                format!(
                    r#"<div class="hpbar" style="width:110px;height:8px;background:#3a3f52;border-radius:4px;overflow:hidden"><i class="hpfill" style="display:block;height:100%;width:{}%;background:var(--seal);transition:width .5s"></i></div><div style="font-size:12px;color:var(--muted);font-variant-numeric:tabular-nums" class="hpnum">{} / {}</div>"#,
                    m.hp as f64 / m.max_hp as f64 * 100.0, m.hp, m.max_hp
                )
            };
            format!(
                r#"<div class="monster {} {}" data-id="{}">{}<div class="body"><div class="aura"></div>{}<div class="weak"></div></div><div class="name">{}</div><div class="stars" title="難度">{}</div>{hp}</div>"#,
                if m.boss { "boss" } else { "" },
                if entering.contains(id) { "entering" } else { "" },
                esc(id),
                if !m.boss && m.elite { r#"<span class="tag">精英</span>"# } else { "" },
                sigil(id, kind),
                esc(&run.monster_name(id, false)),
                stars(m.difficulty)
            )
        })
        .collect();
    set_html("field", &html);
    update_boss(g);
    let done = run.monsters.values().filter(|m| m.status == MonsterStatus::Defeated).count();
    set_html("stat-wave", &format!("第 <b>{}</b> / {} 關・{}", run.stage_idx + 1, run.stages.len(), esc(stage_name(g, run.stage_idx))));
    let left = run.queue.len() + run.field.iter().filter(|id| run.monster(id).status == MonsterStatus::Field).count();
    set_html(
        "stat-dex",
        &format!(
            "{}・圖鑑 <b>{done} / {}</b>",
            if run.boss_in { r#"<b style="color:var(--seal)">魔王戰</b>"#.to_string() } else { format!("剩餘怪物 <b>{left}</b>") },
            run.kps.len()
        ),
    );
}

fn render_helper(g: &Game, id: &str) {
    let Some(f) = by_id("field") else { return };
    let html = format!(
        r#"<div class="monster entering" data-id="{}"><span class="tag" style="background:var(--muted)">援軍</span><div class="body"><div class="aura"></div>{}<div class="weak"></div></div><div class="name">{}</div></div>"#,
        esc(id), sigil(id, Kind::Normal), esc(&g.run().monster_name(id, true))
    );
    let _ = f.insert_adjacent_html("afterbegin", &html);
}

fn render_spirit() {
    set_html(
        "field",
        &format!(
            r#"<div class="monster spirit acting entering" data-id="__spirit"><div class="body"><div class="aura" style="background:radial-gradient(circle, rgba(120,230,200,.5), rgba(120,230,200,0) 68%)"></div>{}<div class="weak"></div></div><div class="name" style="color:#9ff0d0">泉之精靈</div><div style="font-size:12px;color:var(--muted)">不會攻擊你</div></div>"#,
            spirit()
        ),
    );
    set_html("stat-wave", r#"<b style="color:#9ff0d0">精靈之泉</b>"#);
}

pub fn update_hp(g: &Game, id: &str) {
    let m = g.run().monster(id);
    if let Some(el) = mon_el(id) {
        if let Some(f) = el.query_selector(".hpfill").ok().flatten().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
            let _ = f.style().set_property("width", &format!("{}%", m.hp as f64 / m.max_hp as f64 * 100.0));
        }
        if let Some(n) = el.query_selector(".hpnum").ok().flatten() {
            n.set_text_content(Some(&format!("{} / {}", m.hp, m.max_hp)));
        }
    }
    update_boss(g);
}

fn update_boss(g: &Game) {
    let run = g.run();
    let b = run.monster(&run.boss_id);
    let Some(w) = by_id("bosshp") else { return };
    let _ = if run.boss_in { w.class_list().add_1("on") } else { w.class_list().remove_1("on") };
    set_text("boss-name", &format!("魔王　{}", run.monster_name(&run.boss_id, false)));
    set_text("boss-num", &format!("{} / {}", b.hp, b.max_hp));
    if let Some(f) = by_id("boss-fill") {
        let _ = f.style().set_property("width", &format!("{}%", b.hp as f64 / b.max_hp as f64 * 100.0));
    }
}

pub fn update_dock(g: &Game) {
    let Some(run) = g.run.as_ref() else { return };
    if by_id("hearts").is_none() {
        return;
    }
    let ratio = run.hp as f64 / run.max_hp as f64;
    set_html("hearts", &format!(r#"<span class="hpb"><i style="width:{}%" class="{}"></i></span><span class="hpn">{} / {}</span>"#, ratio * 100.0, if ratio < 0.3 { "low" } else { "" }, run.hp, run.max_hp));
    set_text("coins", &format!("金幣 {}", run.coins));
    set_text("streak", &if run.streak > 0 { format!("{} 連擊{}", run.streak, if run.streak >= CRIT_STREAK { "・暴擊" } else { "" }) } else { String::new() });
    if let Some(e) = by_id("energy") {
        let _ = e.style().set_property("width", &format!("{}%", run.energy as f64 / ENERGY_MAX as f64 * 100.0));
    }
    let can = g.phase == Phase::Ask && run.energy >= SKILL_COST;
    for id in ["sk-insight", "sk-freeze"] {
        if let Some(b) = by_id(id) {
            let _ = if can { b.remove_attribute("disabled") } else { b.set_attribute("disabled", "") };
        }
    }
}

pub fn update_pause_btn(g: &Game) {
    let (Some(b), Some(run)) = (by_id("btn-pause"), g.run.as_ref()) else { return };
    let asking = g.phase == Phase::Ask && g.cur.is_some();
    let dodged = asking && g.cur.as_ref().unwrap().t.dodged;
    let spent = asking && (dodged || run.dodges_left == 0);
    let key = format!("{spent}|{}|{dodged}|{asking}", run.dodges_left);
    if b.dataset().get("k").as_deref() == Some(key.as_str()) {
        return;
    }
    let _ = b.dataset().set("k", &key);
    let _ = if spent { b.class_list().add_1("spent") } else { b.class_list().remove_1("spent") };
    if let Some(n) = b.query_selector("b").ok().flatten() {
        n.set_text_content(Some(&run.dodges_left.to_string()));
    }
    let title = if !asking {
        "暫停（P）".to_string()
    } else if run.dodges_left == 0 {
        "已經沒有死角可以躲了".into()
    } else if dodged {
        "這一招已經躲過一次".into()
    } else {
        format!("躲進死角（P）・還能躲 {} 次", run.dodges_left)
    };
    b.set_title(&title);
}

fn type_label_html(c: &Turn) -> String {
    let v = &c.variant;
    let mut s = format!(r#"<span class="badge t-{}">{}</span>"#, serde_json::to_value(v.kind).unwrap().as_str().unwrap(), type_label(v.kind));
    if v.kind.is_ultimate() {
        s.push_str(&format!(r#"<span class="badge pbadge {}">{}</span>"#, if v.allows_partial() { "" } else { "no" }, if v.allows_partial() { "可部分得分" } else { "必須全對" }));
    }
    if v.origin == Origin::Original {
        s.push_str(r#"<span class="badge" style="background:#6b5a26">講義原題</span>"#);
    }
    if v.unordered {
        s.push_str(r#"<span class="badge">順序不限</span>"#);
    }
    if let Some(m) = c.modifier {
        s.push_str(&format!(r#"<span class="badge mod">{}</span>"#, m.name()));
    }
    s
}

pub fn render_turn(g: &Game) {
    let c = g.cur.as_ref().unwrap();
    let t = &c.t;
    for el in query_all(".monster") {
        let acting = el.dataset().get("id").as_deref() == Some(t.kp_id.as_str());
        let _ = if acting { el.class_list().add_1("acting") } else { el.class_list().remove_1("acting") };
    }
    let who = if t.spirit { "泉之精靈".to_string() } else { g.run().monster_name(&t.kp_id, true) };
    let atk = if t.spirit { 0 } else { g.run().monster(&t.kp_id).attack };
    let q = rich_html(&t.variant.question, "qimg", false).replace("＿＿", r#"<u style="text-decoration-color:var(--gold)">　　　</u>"#);
    set_html(
        "castpanel",
        &format!(
            r#"<div class="who"><span>{} 正在詠唱</span>{}</div><div class="q">{q}</div>
    <div class="gauge" id="gauge"><div class="fill" id="gauge-fill"></div><div class="perfect" style="width:{}%"></div></div>
    <div class="gaugeinfo"><span id="gauge-time"></span><span class="gp" id="gauge-perfect"></span><span>蓄力滿就會攻擊你（傷害 {atk}）</span></div>"#,
            esc(&who),
            type_label_html(t),
            PERFECT_RATIO * 100.0
        ),
    );
    if t.variant.kind.is_ultimate() {
        render_spell_zone(g);
    } else {
        render_hand(g);
    }
    update_dock(g);
}

/// 單選：手牌；計算：數字符文
pub fn render_hand(g: &Game) {
    let c = g.cur.as_ref().unwrap();
    let t = &c.t;
    let dark = c.dark_until > 0.0 && now() < c.dark_until;
    if t.variant.kind == QuestionType::Single {
        let roman = ["Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "Ⅵ"];
        let html: String = t
            .cards
            .iter()
            .enumerate()
            .map(|(i, o)| {
                format!(
                    r#"<button type="button" class="card {} {} {}" data-act="card" data-key="{}"><span class="k"><span>{}</span><span>{}</span></span><span>{}</span></button>"#,
                    if t.selected.contains(&o.key) { "sel" } else { "" },
                    if t.burned.contains(&o.key) { "burned" } else { "" },
                    if dark { "facedown" } else { "" },
                    o.key, roman.get(i).unwrap_or(&""), i + 1, rich_html(&o.text, "cimg", false)
                )
            })
            .collect();
        set_html("hand", &html);
        set_html("actions", r#"<button class="btn" type="button" id="btn-play" data-act="play">出牌</button><span class="keys">數字鍵選牌・再按一次或 Enter 出牌</span>"#);
    } else {
        let n = t.inputs.len();
        let html: String = t
            .inputs
            .iter()
            .enumerate()
            .map(|(i, v)| {
                format!(
                    r#"<div class="rune calc"><label for="rune-{i}">數字符文{}</label><input id="rune-{i}" data-i="{i}" data-input="rune" autocomplete="off" inputmode="decimal" value="{}"><div class="expect"></div></div>"#,
                    if n > 1 { format!(" {}", i + 1) } else { String::new() },
                    esc(v)
                )
            })
            .collect();
        set_html("hand", &html);
        set_html("actions", r#"<button class="btn" type="button" id="btn-play" data-act="play">施放</button><span class="keys">Enter 施放</span>"#);
        if let Some(f) = by_id("rune-0") {
            let _ = f.focus();
        }
    }
    update_play_btn(g);
}

pub fn update_play_btn(g: &Game) {
    let (Some(b), Some(c)) = (by_id("btn-play"), g.cur.as_ref()) else { return };
    let ok = if c.t.variant.kind == QuestionType::Single { !c.t.selected.is_empty() } else { c.t.inputs.iter().all(|x| !norm(x).is_empty()) };
    let _ = if ok { b.remove_attribute("disabled") } else { b.set_attribute("disabled", "") };
}

/// 多選、填充：咒語＋魔法陣
fn render_spell_zone(g: &Game) {
    let fill = g.cur.as_ref().unwrap().t.variant.kind == QuestionType::Fill;
    set_html(
        "hand",
        &format!(
            r#"<div class="spellzone"><div class="spells left" id="spells-l"></div>
    <div><div class="circle" id="circle"><div class="rings">{}</div><div id="orbs"></div><button class="core" type="button" id="core" data-act="core">發動<br>大招</button></div>
      <div class="circlehint">{}</div></div>
    <div class="spells right" id="spells-r"></div></div>"#,
            magic_circle(),
            if fill { "點咒語填入空位・點空位可指定位置・點已放入的咒語可取回" } else { "點咒語放進魔法陣・點魔法陣上的咒語可取回" }
        ),
    );
    set_html("actions", r#"<span class="keys">數字鍵放入咒語・空白鍵點魔法陣中央（按兩次發動）・Esc 清空</span>"#);
    render_spells(g);
}

pub fn render_spells(g: &Game) {
    let c = g.cur.as_ref().unwrap();
    let t = &c.t;
    let dark = c.dark_until > 0.0 && now() < c.dark_until;
    let used = |id: &String| if t.variant.kind == QuestionType::Multi { t.chosen.contains(id) } else { t.slots.iter().any(|s| s.as_ref() == Some(id)) };
    let html = |i: usize| {
        let sp = &t.spells[i];
        format!(
            r#"<button type="button" class="spell {} {} {}" data-act="spell" data-sid="{}"><span class="n">{}</span>{}</button>"#,
            if used(&sp.id) { "used" } else { "" },
            if t.burned.contains(&sp.id) { "burned" } else { "" },
            if dark { "facedown" } else { "" },
            sp.id, i + 1, rich_html(&sp.text, "simg", false)
        )
    };
    let half = t.spells.len().div_ceil(2);
    set_html("spells-l", &(0..half).map(html).collect::<String>());
    set_html("spells-r", &(half..t.spells.len()).map(html).collect::<String>());
    render_orbs(g);
}

fn render_orbs(g: &Game) {
    let c = g.cur.as_ref().unwrap();
    let t = &c.t;
    let txt = |id: &str| t.spells.iter().find(|s| s.id == id).map(|s| rich_html(&s.text, "oimg", false)).unwrap_or_default();
    let html: String = if t.variant.kind == QuestionType::Multi {
        t.chosen.iter().map(|id| format!(r#"<button type="button" class="orb" data-act="orb" data-sid="{id}">{}</button>"#, txt(id))).collect()
    } else {
        t.slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let sel = if c.slot_sel == Some(i) { "slotsel" } else { "" };
                match s {
                    Some(id) => format!(
                        r#"<button type="button" class="orb {sel}" data-act="orb" data-slot="{i}" data-sid="{id}">{}{}</button>"#,
                        if t.variant.unordered { String::new() } else { format!(r#"<b style="color:var(--gold)">{}</b> "#, i + 1) },
                        txt(id)
                    ),
                    None => format!(
                        r#"<button type="button" class="orb empty {sel}" data-act="orb" data-slot="{i}">{}</button>"#,
                        if t.variant.unordered { "空位".into() } else { format!("空位 {}", i + 1) }
                    ),
                }
            })
            .collect()
    };
    set_html("orbs", &html);
}

fn update_core(g: &Game) {
    let (Some(b), Some(c)) = (by_id("core"), g.cur.as_ref()) else { return };
    let confirm = c.confirm_until > 0.0;
    let _ = if confirm { b.class_list().add_1("confirm") } else { b.class_list().remove_1("confirm") };
    b.set_inner_html(if confirm { "確定<br>發動？" } else { "發動<br>大招" });
}

// ===== 流程 =====

pub fn next_turn(g: &mut Game) {
    if g.screen != Screen::Battle || g.run.is_none() {
        return;
    }
    if by_id("hand").is_some() {
        set_html("hand", "");
        set_html("actions", "");
        set_html("castpanel", r#"<div class="q" style="color:var(--muted)">下一招蓄勢中……</div>"#);
    }
    let wait = refill(g, true);
    if wait > 0 {
        later(g.id, wait, start_turn);
    } else {
        start_turn(g);
    }
}

/// 補怪物上場。回傳要等多久才出下一招（毫秒）
pub fn refill(g: &mut Game, anim: bool) -> u64 {
    let (added, boss) = g.run_mut().refill();
    if boss {
        render_field(g, &added);
        let name = g.run().monster_name(&g.run().boss_id, false);
        banner("魔王出現", Some(&name));
        sound::boss();
        shake(true);
        g.paused = true;
        let id = g.id;
        later(id, 1500, move |_| {
            overlays::story_scene(vec![story::boss_appears(&name)], 2600, false, move |_| {
                with(|g| {
                    if g.id == id {
                        g.paused = false
                    }
                });
            });
        });
        return 4400;
    }
    render_field(g, if anim { &added } else { &[] });
    if added.is_empty() { 0 } else { 500 }
}

pub fn start_turn(g: &mut Game) {
    let records = g.state.records.get_untracked();
    let (step, escaped) = g.run_mut().next_step(&records);
    for id in &escaped {
        if let Some(el) = mon_el(id) {
            let p = center(&el);
            float_text(p.x, p.y, "逃走了", "#9aa0b4", 26.0);
            let _ = el.class_list().add_1("dying");
        }
    }
    match step {
        NextStep::Defeat => end_run(g, EndReason::Defeat),
        NextStep::StageClear => {
            if escaped.is_empty() {
                stage_clear(g)
            } else {
                later(g.id, 900, stage_clear)
            }
        }
        NextStep::AllEscaped { end } => match end {
            Some(r) => later(g.id, 700, move |g| end_run(g, r)),
            None => later(g.id, 700, next_turn),
        },
        NextStep::Begin { kp, variant, helper, seen } => begin_turn(g, &kp, &variant, helper, false, seen, false),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn begin_turn(g: &mut Game, kp: &str, v: &crate::models::question_bank::Variant, helper: bool, spirit_turn: bool, seen: bool, quiet: bool) {
    let records = g.state.records.get_untracked();
    let t = g.run_mut().begin_turn(&records, kp, v, helper, spirit_turn, seen);
    start_cur(g, t, quiet);
}

fn start_cur(g: &mut Game, t: Turn, quiet: bool) {
    let n = now();
    let dark_until = match (t.modifier, t.seen) {
        (Some(Modifier::Dark), _) => n + 2600.0,
        (_, true) => n + 1500.0,
        _ => 0.0,
    };
    let ult = t.is_ultimate();
    let kind = t.variant.kind;
    let modifier = t.modifier;
    let (kp, helper, spirit_turn, seen) = (t.record_kp.clone(), t.helper, t.spirit, t.seen);
    g.cur = Some(Cur { t, frozen_until: 0.0, dark_until, confirm_until: 0.0, last_tick: i64::MIN, confused: false, circle: Circle { speed: 0.5, radius: 1.0, ..Default::default() }, slot_sel: None, result: None });
    g.phase = Phase::Ask;
    if spirit_turn {
        render_spirit();
    } else {
        render_field(g, &[]);
        if helper {
            render_helper(g, &kp);
        }
    }
    render_turn(g);
    if quiet {
    } else if seen {
        banner("那一招又來了", Some("牠有防備了：先蓋牌・不能完美破招・不算連擊"));
        sound::charge();
    } else if spirit_turn {
        banner("精靈之泉", Some("答對：攻擊 +20% 並回滿生命・答錯：回復 15 點"));
    } else if ult {
        if let Some(el) = mon_el(&kp) {
            let _ = el.class_list().add_1("exposed");
        }
        sound::weak();
        banner("弱點暴露", Some("選咒語填進魔法陣，點中央發動大招"));
    } else if let Some(m) = modifier {
        banner(m.name(), Some(m.description()));
        sound::charge();
    }
    let coach_key = if ult { "circle" } else if kind == QuestionType::Calc { "calc" } else { "card" };
    let turns = g.run().turns;
    later(g.id, if ult || spirit_turn { 1300 } else { 300 }, move |g| {
        if g.phase != Phase::Ask || g.run().turns != turns {
            return;
        }
        let energy = g.run().energy;
        if !coach(g, coach_key) && !(energy >= SKILL_COST && coach(g, "skill")) && modifier.is_some() {
            coach(g, "mod");
        }
    });
    if ult {
        if let Some(m) = modifier {
            later(g.id, 1500, move |g| {
                if g.run().turns == turns {
                    let (w, h) = viewport();
                    float_text(w / 2.0, h * 0.3, m.name(), "#ff8a73", 34.0);
                    sound::charge();
                }
            });
        }
    }
}

/// 暫停、教學提示期間，時停、暗牌、確認大招、魔法陣動畫的時間點一起往後延
pub fn shift_timers(g: &mut Game, ms: f64) {
    let Some(c) = g.cur.as_mut() else { return };
    if ms <= 0.0 {
        return;
    }
    for t in [&mut c.frozen_until, &mut c.dark_until, &mut c.confirm_until] {
        if *t > 0.0 {
            *t += ms;
        }
    }
    if c.circle.cast_start > 0.0 {
        c.circle.cast_start += ms;
    }
}

/// 從死角回來：剛才那招收起來，換一招
pub fn swap_after_dodge(g: &mut Game) {
    let records = g.state.records.get_untracked();
    let Some(cur) = g.cur.take() else { return };
    let old = cur.t;
    let Some((next, same)) = g.run_mut().swap_after_dodge(&records, &old) else {
        g.cur = Some(Cur { t: old, ..cur });
        return;
    };
    start_cur(g, next, true);
    banner("被發現了！", Some(if same { "牠換了一招，剛才閃過的那招之後還會再來" } else { "另一隻敵人先出手了，剛才閃過的那招之後還會再來" }));
}

// ===== 主迴圈：蓄力計時＋魔法陣旋轉 =====

pub fn frame(g: &mut Game) {
    let n = now();
    let dt = ((n - g.last_t) / 1000.0).min(0.1);
    g.last_t = n;
    if g.screen != Screen::Battle || g.run.is_none() {
        return;
    }
    update_pause_btn(g);
    let hidden = document().hidden();
    if g.cur.is_none() || hidden || g.paused || g.user_pause > 0.0 {
        return;
    }
    if g.phase == Phase::Ask {
        let c = g.cur.as_mut().unwrap();
        let frozen = n < c.frozen_until;
        if !frozen {
            c.t.left -= dt;
        }
        let ratio = (c.t.left / c.t.total).max(0.0);
        if let Some(f) = by_id("gauge-fill") {
            let _ = f.style().set_property("width", &format!("{}%", (1.0 - ratio) * 100.0));
        }
        if let Some(gw) = by_id("gauge") {
            let _ = gw.class_list().toggle_with_force("danger", ratio < 0.25 && !frozen);
            let _ = gw.class_list().toggle_with_force("frozen", frozen);
        }
        set_text("gauge-time", &if frozen { "時間停止".to_string() } else { format!("{:.1} 秒", c.t.left.max(0.0)) });
        set_text(
            "gauge-perfect",
            if c.t.seen { "敵人有防備・不能完美破招" } else if 1.0 - ratio <= PERFECT_RATIO { "完美破招中" } else { "" },
        );
        if let Some(el) = mon_el(&c.t.kp_id) {
            let _ = el.style().set_property("--charge", &format!("{:.3}", 1.0 - ratio));
            let _ = el.class_list().toggle_with_force("danger", ratio < 0.25);
        }
        let tick = (c.t.left * 4.0).floor() as i64;
        if ratio < 0.25 && !frozen && tick != c.last_tick {
            c.last_tick = tick;
            sound::tick();
        }
        let confuse_now = c.t.modifier == Some(Modifier::Confuse) && !c.confused && ratio < 0.6;
        if confuse_now {
            c.confused = true;
        }
        if c.dark_until > 0.0 && n > c.dark_until {
            c.dark_until = 0.0;
            for x in query_all(".facedown") {
                let _ = x.class_list().remove_1("facedown");
                retrigger(&x, "flip");
            }
        }
        let core_reset = c.confirm_until > 0.0 && n > c.confirm_until;
        if core_reset {
            c.confirm_until = 0.0;
        }
        let out = c.t.left <= 0.0;
        if core_reset {
            update_core(g);
        }
        if confuse_now {
            confuse(g);
        }
        if out {
            timeout(g);
        }
    }
    if g.cur.as_ref().is_some_and(|c| c.t.variant.kind.is_ultimate()) {
        spin_circle(g, dt, n);
    }
}

fn confuse(g: &mut Game) {
    let ult = g.cur.as_ref().unwrap().t.is_ultimate();
    for x in query_all(if ult { ".spell" } else { ".card" }) {
        animate(
            &x,
            &[&[("transform", "none".into())], &[("transform", "translateY(-30px) rotate(10deg)".into()), ("opacity", ".2".into())], &[("transform", "none".into())]],
            &[("duration", 450.0.into())],
        );
    }
    let id = g.id;
    later(id, 220, |g| {
        if g.phase != Phase::Ask {
            return;
        }
        let c = g.cur.as_mut().unwrap();
        if c.t.is_ultimate() {
            c.t.spells = shuffle(&c.t.spells);
            render_spells(g);
        } else {
            c.t.cards = shuffle(&c.t.cards);
            render_hand(g);
        }
    });
    let (w, h) = viewport();
    float_text(w / 2.0, h * 0.62, "選項被打亂！", "#ff8a73", 34.0);
    sound::charge();
}

// ===== 作答 =====

pub fn pick_card(g: &mut Game, key: &str) {
    if g.phase != Phase::Ask {
        return;
    }
    let c = g.cur.as_mut().unwrap();
    if c.t.burned.iter().any(|k| k == key) || (c.dark_until > 0.0 && now() < c.dark_until) {
        return;
    }
    if c.t.selected.first().map(String::as_str) == Some(key) {
        return submit_card(g);
    }
    c.t.selected = vec![key.to_string()];
    sound::select();
    for el in query_all(".card[data-key]") {
        let on = el.dataset().get("key").as_deref() == Some(key);
        let _ = el.class_list().toggle_with_force("sel", on);
    }
    update_play_btn(g);
}

pub fn submit_card(g: &mut Game) {
    if g.phase != Phase::Ask {
        return;
    }
    let c = g.cur.as_ref().unwrap();
    let t = &c.t;
    if t.variant.kind == QuestionType::Single && t.selected.is_empty() {
        return;
    }
    if t.variant.kind == QuestionType::Calc && t.inputs.iter().any(|x| norm(x).is_empty()) {
        return;
    }
    g.phase = Phase::Anim;
    let gr = grade(&t.variant, &t.response());
    let perfect = gr.ratio >= 1.0 && !t.seen && t.charge() <= PERFECT_RATIO;
    let full = gr.ratio >= 1.0;
    g.cur.as_mut().unwrap().result = Some(TurnResult { ratio: gr.ratio, per: gr.per_blank, perfect, kind: if full { ResultKind::Full } else { ResultKind::Fail }, timeout: false });
    if full {
        card_attack(g, perfect)
    } else {
        player_fail(g, false)
    }
}

fn timeout(g: &mut Game) {
    if g.phase != Phase::Ask {
        return;
    }
    g.phase = Phase::Anim;
    let c = g.cur.as_mut().unwrap();
    c.result = Some(TurnResult { ratio: 0.0, per: vec![], perfect: false, kind: ResultKind::Fail, timeout: true });
    if c.t.is_ultimate() {
        shatter_circle(false);
    }
    player_fail(g, true);
}

fn card_attack(g: &mut Game, perfect: bool) {
    let (seen, kind, helper, spirit_turn, kp) = {
        let t = &g.cur.as_ref().unwrap().t;
        (t.seen, t.variant.kind, t.helper, t.spirit, t.kp_id.clone())
    };
    if spirit_turn {
        g.run_mut().on_correct(perfect, seen);
        return spring_result(g, true);
    }
    g.run_mut().on_correct(perfect, seen);
    let dmg = if helper { 0 } else { g.run().damage(kind, perfect, seen) };
    let crit = g.run().is_crit(perfect, seen);
    let tc = body_center(&kp);
    let src: Vec<HtmlElement> = if kind == QuestionType::Single {
        g.cur.as_ref().unwrap().t.selected.iter().filter_map(|k| query(&format!(r#".card[data-key="{k}"]"#))).collect()
    } else {
        query_all(".rune")
    };
    sound::whoosh();
    let k = stage_scale();
    for el in src {
        let r = el.get_bounding_client_rect();
        let clone: HtmlElement = el.clone_node_with_deep(true).unwrap().dyn_into().unwrap();
        let (w0, h0, cx, cy) = (r.width() / k, r.height() / k, r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
        let s = clone.style();
        for (p, v) in [("position", "fixed".to_string()), ("left", format!("{}px", cx - w0 / 2.0)), ("top", format!("{}px", cy - h0 / 2.0)), ("width", format!("{w0}px")), ("height", format!("{h0}px")), ("margin", "0".into()), ("z-index", "40".into()), ("pointer-events", "none".into()), ("transform", format!("scale({k})"))] {
            let _ = s.set_property(p, &v);
        }
        let _ = document().body().unwrap().append_child(&clone);
        let _ = el.style().set_property("visibility", "hidden");
        let (dx, dy) = (tc.x - cx, tc.y - cy);
        animate(
            &clone,
            &[
                &[("transform", format!("scale({k})"))],
                &[("transform", format!("translate({}px, {}px) rotate(180deg) scale({})", dx * 0.5, dy * 0.5 - 60.0, k * 0.8))],
                &[("transform", format!("translate({dx}px, {dy}px) rotate(360deg) scale({})", k * 0.3)), ("opacity", ".2".into())],
            ],
            &[("duration", 420.0.into()), ("easing", "cubic-bezier(.5,0,.9,.6)".into()), ("fill", "forwards".into())],
        );
        after(440, move || clone.remove());
    }
    later(g.id, 420, move |g| {
        slash(tc.x, tc.y, if crit { "#ffd27a" } else { "#fff" });
        burst(tc.x, tc.y, if crit { "#ffcf5a" } else { "#ff7a52" }, if crit { 70 } else { 40 }, if crit { 10.0 } else { 7.0 }, 4.0);
        if crit { sound::crit() } else { sound::hit() }
        shake(crit);
        deal_damage(g, dmg, tc, if crit { "#ffd27a" } else { "#fff" }, if crit { 62.0 } else { 48.0 }, perfect.then_some(("完美破招", "#ffd27a")), true);
    });
}

fn deal_damage(g: &mut Game, dmg: i32, at: Point, color: &str, size: f64, label: Option<(&str, &str)>, full: bool) {
    let (kp, helper, seen) = {
        let t = &g.cur.as_ref().unwrap().t;
        (t.kp_id.clone(), t.helper, t.seen)
    };
    let target = mon_el(&kp);
    if let Some(t) = &target {
        retrigger(t, "hurt");
    }
    let mut defeated = false;
    if helper {
        float_text(at.x, at.y - 40.0, "擊退援軍", "#cfe2ff", 30.0);
    } else {
        defeated = g.run_mut().hit_monster(&kp, dmg);
        update_hp(g, &kp);
        float_text(at.x, at.y - 30.0, &format!("−{dmg}"), color, size);
        if let Some((l, c)) = label {
            float_text(at.x, at.y - 100.0, l, c, 30.0);
        }
        let streak = g.run().streak;
        if streak > CRIT_STREAK && full && !seen {
            float_text(at.x + 100.0, at.y - 60.0, &format!("{streak} 連擊"), "#ffd27a", 24.0);
        }
        if defeated {
            let k2 = kp.clone();
            later(g.id, 350, move |g| kill_monster(g, &k2));
        }
    }
    if let Some(t) = &target {
        let _ = t.class_list().remove_1("exposed");
    }
    g.run_mut().check_escape(&kp);
    update_dock(g);
    later(g.id, if defeated && !helper { 1000 } else { 600 }, show_feedback);
}

fn kill_monster(g: &mut Game, id: &str) {
    let gain = g.run_mut().reward(id);
    let Some(el) = mon_el(id) else { return };
    let p = el.query_selector(".body").ok().flatten().map(|b| center(&b)).unwrap_or(Point { x: 0.0, y: 0.0 });
    later(g.id, 300, move |g| {
        float_text(p.x + 70.0, p.y + 30.0, &format!("+{gain} 金幣"), "#ffd25a", 24.0);
        update_dock(g);
    });
    burst(p.x, p.y, "#f1e8d6", 80, 9.0, 5.0);
    burst(p.x, p.y, "#d4ad52", 40, 6.0, 3.0);
    sound::die();
    let boss = g.run().monster(id).boss;
    float_text(p.x, p.y - 20.0, if boss { "魔王討伐" } else { "收進圖鑑" }, "#d4ad52", if boss { 54.0 } else { 34.0 });
    if g.run().monster(id).hidden {
        let title = g.run().kp(id).title.clone();
        if let Some(nm) = el.query_selector(".name").ok().flatten() {
            nm.set_text_content(Some(&title));
        }
        float_text(p.x, p.y + 40.0, &format!("真名：{title}"), "#f1e8d6", 26.0);
    }
    let _ = el.class_list().add_1("dying");
}

/// 魔法陣：點中央第一次＝確認，第二次＝發動
pub fn core_click(g: &mut Game) {
    if g.phase != Phase::Ask {
        return;
    }
    let c = g.cur.as_mut().unwrap();
    let filled = if c.t.variant.kind == QuestionType::Multi { c.t.chosen.len() } else { c.t.slots.iter().flatten().count() };
    if filled == 0 {
        if let Some(el) = by_id("circle") {
            retrigger(&el, "glitch");
            let p = center(&el);
            float_text(p.x, p.y - 120.0, "魔法陣是空的", "#ff8a73", 24.0);
        }
        return;
    }
    if c.confirm_until == 0.0 {
        c.confirm_until = now() + 2500.0;
        sound::select();
        update_core(g);
        return;
    }
    c.confirm_until = 0.0;
    cast_circle(g);
}

fn cast_circle(g: &mut Game) {
    g.phase = Phase::Anim;
    let c = g.cur.as_mut().unwrap();
    let gr = grade(&c.t.variant, &c.t.response());
    let perfect = gr.ratio >= 1.0 && !c.t.seen && c.t.charge() <= PERFECT_RATIO;
    let kind = if gr.ratio >= 1.0 {
        ResultKind::Full
    } else if gr.ratio > 0.0 && c.t.variant.allows_partial() {
        ResultKind::Partial
    } else {
        ResultKind::Fail
    };
    c.result = Some(TurnResult { ratio: gr.ratio, per: gr.per_blank, perfect, kind, timeout: false });
    c.circle.casting = true;
    c.circle.cast_start = now();
    sound::spin();
    for el in query_all(".spell") {
        let _ = el.style().set_property("pointer-events", "none");
    }
}

fn spin_circle(g: &mut Game, dt: f64, n: f64) {
    let Some(el) = by_id("circle") else { return };
    let c = g.cur.as_mut().unwrap();
    let ci = &mut c.circle;
    let mut r = 1.0;
    let mut resolve = false;
    if ci.casting {
        let t = ((n - ci.cast_start) / CAST_MS).min(1.0);
        ci.speed = 0.5 + t * t * 26.0;
        r = 1.0 - t * t * 0.92;
        if t >= 1.0 && !ci.done {
            ci.done = true;
            resolve = true;
        }
    } else if ci.done {
        r = 0.08;
    }
    ci.angle += ci.speed * dt;
    ci.radius = r;
    let (angle, casting, done) = (ci.angle, ci.casting, ci.done);
    if let Some(rings) = el.query_selector(".rings").ok().flatten().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = rings.style().set_property("transform", &format!("rotate({angle}rad)"));
    }
    if let Some(inner) = el.query_selector(".rings .inner").ok().flatten() {
        let _ = inner.set_attribute("transform", &format!("rotate({} 50 50)", -angle * 2.0 * 57.3));
    }
    let orbs = el.query_selector_all(".orb").unwrap();
    let cnt = orbs.length().max(1) as f64;
    let r0 = 118.0 * r;
    for i in 0..orbs.length() {
        let Some(o) = orbs.item(i).and_then(|x| x.dyn_into::<HtmlElement>().ok()) else { continue };
        let a = angle + i as f64 * std::f64::consts::TAU / cnt - std::f64::consts::FRAC_PI_2;
        let _ = o.style().set_property("transform", &format!("translate(calc({}px - 50%), calc({}px - 50%)) scale({})", 140.0 + a.cos() * r0, 140.0 + a.sin() * r0, 0.5 + r * 0.5));
        let _ = o.style().set_property("opacity", &if casting || done { r.max(0.15).to_string() } else { "1".into() });
    }
    if resolve {
        resolve_circle(g);
    }
}

fn resolve_circle(g: &mut Game) {
    let Some(el) = by_id("circle") else { return };
    let cc = center(&el);
    let (r, kp, helper, spirit_turn, seen) = {
        let c = g.cur.as_ref().unwrap();
        (c.result.clone().unwrap(), c.t.kp_id.clone(), c.t.helper, c.t.spirit, c.t.seen)
    };
    let tc = body_center(&kp);
    if spirit_turn && r.kind != ResultKind::Fail {
        let _ = el.class_list().add_1(if r.kind == ResultKind::Full { "lit" } else { "glitch" });
        if r.kind == ResultKind::Full {
            g.run_mut().on_correct(r.perfect, seen);
            ring(cc.x, cc.y, 40.0, "#9ff0d0", 90, 7.0, 4.0);
            sound::ult();
        }
        let ok = r.kind == ResultKind::Full;
        later(g.id, 700, move |g| spring_result(g, ok));
        return;
    }
    match r.kind {
        ResultKind::Full => {
            let _ = el.class_list().add_1("lit");
            ring(cc.x, cc.y, 40.0, "#ffe08a", 90, 7.0, 4.0);
            sound::ult();
            shake(true);
            g.run_mut().on_correct(r.perfect, seen);
            g.run_mut().ults += 1;
            let dmg = if helper { 0 } else { g.run().damage(QuestionType::Multi, r.perfect, seen) };
            let perfect = r.perfect;
            later(g.id, 380, move |g| {
                beam(cc, tc, "#ffd25a", 1.6);
                beam(cc, tc, "#fff6c8", 0.8);
                later(g.id, 180, move |g| {
                    burst(tc.x, tc.y, "#ffd25a", 110, 13.0, 5.0);
                    slash(tc.x, tc.y, "#fff");
                    slash(tc.x + 20.0, tc.y - 15.0, "#ffd27a");
                    sound::crit();
                    shake(true);
                    deal_damage(g, dmg, tc, "#ffd27a", 72.0, Some((if perfect { "完美大招" } else { "大招命中" }, "#ffd27a")), true);
                });
            });
        }
        ResultKind::Partial => {
            let _ = el.class_list().add_1("glitch");
            sound::glitch();
            g.run_mut().streak = 0;
            let dmg = if helper { 0 } else { 1.max((ATTACK * r.ratio).round() as i32) };
            let pct = (r.ratio * 100.0).round();
            later(g.id, 950, move |g| {
                beam(cc, tc, "#9fb4d8", 0.6);
                sound::hit();
                burst(tc.x, tc.y, "#9fb4d8", 30, 6.0, 4.0);
                let label = format!("咒語不完整（答對 {pct}%）");
                deal_damage(g, dmg, tc, "#c8d6f0", 40.0, Some((&label, "#c8d6f0")), false);
            });
        }
        ResultKind::Fail => {
            shatter_circle(true);
            if spirit_turn {
                spring_result(g, false)
            } else {
                player_fail(g, false)
            }
        }
    }
}

fn shatter_circle(with_sound: bool) {
    let Some(el) = by_id("circle") else { return };
    let cc = center(&el);
    let _ = el.class_list().add_1("broken");
    ring(cc.x, cc.y, 120.0, "#cfe2ff", 80, 6.0, 3.0);
    ring(cc.x, cc.y, 70.0, "#ffd25a", 40, 4.0, 2.0);
    for o in query_all("#circle .orb") {
        let p = center(&o);
        burst(p.x, p.y, "#9fb4d8", 12, 5.0, 2.0);
        let _ = o.style().set_property("opacity", "0");
    }
    if with_sound {
        sound::shatter();
    }
    float_text(cc.x, cc.y, "魔法陣碎裂", "#cfe2ff", 30.0);
}

fn player_fail(g: &mut Game, is_timeout: bool) {
    let (spirit_turn, kp, is_boss, kind, sel) = {
        let t = &g.cur.as_ref().unwrap().t;
        (t.spirit, t.kp_id.clone(), t.is_boss, t.variant.kind, t.selected.clone())
    };
    g.run_mut().streak = 0;
    if spirit_turn {
        return spring_result(g, false);
    }
    if !is_timeout && kind == QuestionType::Single {
        for k in &sel {
            if let Some(el) = query(&format!(r#".card[data-key="{k}"]"#)) {
                let p = center(&el);
                burst(p.x, p.y, "#c9b48a", 25, 5.0, 3.0);
            }
        }
        sound::wrong();
    }
    let src = mon_el(&kp);
    if let Some(s) = &src {
        let _ = s.class_list().remove_1("exposed");
        retrigger(s, "lunge");
    }
    let dmg = g.run().monster(&kp).attack;
    later(g.id, 260, move |g| {
        let from = body_center(&kp);
        let Some(hearts) = by_id("hearts") else { return };
        let to = center(&hearts);
        let id = g.id;
        projectile(from, to, if is_boss { "#ff5a2a" } else { "#e2442b" }, 380.0, if is_boss { 1.6 } else { 1.0 }, move || {
            with(|g| {
                if g.id != id || g.run.is_none() {
                    return;
                }
                let run = g.run_mut();
                run.hp = (run.hp - dmg).max(0);
                burst(to.x, to.y, "#ff4a2a", 50, 8.0, 4.0);
                sound::enemy_hit();
                shake(true);
                vignette("hurt", 350);
                retrigger(&hearts, "hit");
                float_text(to.x, to.y - 30.0, &format!("−{dmg}"), "#ff6a4a", 52.0);
                if is_timeout {
                    let (w, h) = viewport();
                    float_text(w / 2.0, h * 0.45, "來不及了！", "#ff8a73", 44.0);
                }
                g.run_mut().check_escape(&kp);
                update_dock(g);
                later(id, 500, show_feedback);
            });
        });
    });
}

fn show_feedback(g: &mut Game) {
    g.phase = Phase::Feedback;
    let (t, r) = {
        let c = g.cur.as_ref().unwrap();
        (c.t.clone(), c.result.clone().unwrap())
    };
    let v = &t.variant;
    let ok = r.kind == ResultKind::Full;
    let outcome = if r.timeout {
        None
    } else {
        Some(match r.kind {
            ResultKind::Full => Outcome::Full,
            ResultKind::Partial => Outcome::Partial,
            ResultKind::Fail => Outcome::Fail,
        })
    };
    let mut records = g.state.records.get_untracked();
    g.run_mut().finish_turn(&mut records, &t, outcome, r.perfect);
    g.state.records.set(records);
    // 在原地標示對錯：答錯時正確的牌／咒語發亮
    match v.kind {
        QuestionType::Single => {
            for el in query_all(".card[data-key]") {
                let key = el.dataset().get("key").unwrap_or_default();
                let sel = t.selected.contains(&key);
                let ans = v.answer.keys().contains(&key);
                let _ = el.set_attribute("disabled", "");
                let _ = el.class_list().remove_3("sel", "facedown", "burned");
                let _ = el.style().remove_property("visibility");
                let cls = if sel && ans { "right" } else if sel { "wrong" } else if ans { "missed" } else { "" };
                if !cls.is_empty() {
                    let _ = el.class_list().add_1(cls);
                }
            }
        }
        QuestionType::Calc => {
            for (i, el) in query_all(".rune").into_iter().enumerate() {
                let _ = el.style().remove_property("visibility");
                let _ = el.class_list().add_1(if r.per.get(i).copied().unwrap_or(false) { "right" } else { "wrong" });
                if let Some(inp) = el.query_selector("input").ok().flatten() {
                    let _ = inp.set_attribute("disabled", "");
                }
            }
        }
        _ => {
            for el in query_all(".spell") {
                let sid = el.dataset().get("sid").unwrap_or_default();
                let Some(sp) = t.spells.iter().find(|s| s.id == sid) else { continue };
                let used = if v.kind == QuestionType::Multi { t.chosen.contains(&sid) } else { t.slots.iter().any(|s| s.as_deref() == Some(sid.as_str())) };
                let ans = t.spell_is_answer(sp);
                let _ = el.class_list().remove_3("used", "facedown", "burned");
                let _ = el.set_attribute("disabled", "");
                let cls = if used && ans { "right" } else if used { "wrong" } else if ans { "missed" } else { "" };
                if !cls.is_empty() {
                    let _ = el.class_list().add_1(cls);
                }
            }
        }
    }
    if !ok {
        toast_below("castpanel", &format!("正解：{}", crate::models::question_bank::text_format::plain(&v.answer_text())), 2100);
    }
    if !t.spirit && g.run().monster(&t.kp_id).status == MonsterStatus::Escaped {
        if let Some(el) = mon_el(&t.kp_id) {
            let p = center(&el);
            float_text(p.x, p.y, "逃走了", "#9aa0b4", 26.0);
            let _ = el.class_list().add_1("dying");
        }
    }
    let turns = g.run().turns;
    later(g.id, if ok { 650 } else { 2100 }, move |g| {
        if g.run.as_ref().is_some_and(|r| r.turns == turns) && g.phase == Phase::Feedback {
            advance(g);
        }
    });
}

fn advance(g: &mut Game) {
    if g.phase != Phase::Feedback {
        return;
    }
    g.phase = Phase::Idle;
    if g.run().hp <= 0 {
        return end_run(g, EndReason::Defeat);
    }
    if matches!(g.event, Some(Event::Spring)) {
        g.event = None;
        let next = g.run().stage_idx + 1;
        return super::start_stage(g, next, None);
    }
    let boss = g.run().monster(&g.run().boss_id).status;
    if boss == MonsterStatus::Defeated {
        return end_run(g, EndReason::Clear);
    }
    if g.run().boss_in && boss == MonsterStatus::Escaped {
        return end_run(g, EndReason::BossEscaped);
    }
    if !g.run().is_final_stage() && g.run().stage_done() {
        return stage_clear(g);
    }
    next_turn(g);
}

fn stage_clear(g: &mut Game) {
    g.phase = Phase::Idle;
    sound::win();
    banner("關卡完成", Some(stage_name(g, g.run().stage_idx)));
    later(g.id, 1700, |g| {
        g.screen = Screen::Map;
        super::interlude::render_map(g);
    });
}

pub fn end_run(g: &mut Game, reason: EndReason) {
    if g.phase == Phase::End {
        return;
    }
    overlays::remove_pause_menu();
    g.user_pause = 0.0;
    g.phase = Phase::End;
    g.run_mut().end_reason = Some(reason);
    g.screen = Screen::Result;
    super::record_run(g);
    if reason == EndReason::Defeat { sound::lose() } else { sound::win() }
    super::result::render_result(g);
}

// ===== 技能 =====

pub fn use_insight(g: &mut Game) {
    if g.phase != Phase::Ask || g.run().energy < SKILL_COST {
        return;
    }
    let c = g.cur.as_mut().unwrap();
    let t = &mut c.t;
    let mut done = false;
    match t.variant.kind {
        QuestionType::Single => {
            let keys = t.variant.answer.keys().to_vec();
            let cand: Vec<String> = t.cards.iter().filter(|o| !keys.contains(&o.key) && !t.burned.contains(&o.key)).map(|o| o.key.clone()).collect();
            if let Some(k) = pick(&cand).cloned() {
                t.burned.push(k.clone());
                t.selected.retain(|x| x != &k);
                if let Some(el) = query(&format!(r#".card[data-key="{k}"]"#)) {
                    let p = center(&el);
                    burst(p.x, p.y, "#7ab8ff", 40, 6.0, 4.0);
                    let _ = el.class_list().add_1("burned");
                    let _ = el.class_list().remove_1("sel");
                }
                done = true;
            }
        }
        QuestionType::Multi | QuestionType::Fill => {
            let cand: Vec<String> = t.spells.iter().filter(|s| !t.spell_is_answer(s) && !t.burned.contains(&s.id)).map(|s| s.id.clone()).collect();
            if let Some(sid) = pick(&cand).cloned() {
                t.burned.push(sid.clone());
                t.chosen.retain(|x| x != &sid);
                for s in t.slots.iter_mut() {
                    if s.as_deref() == Some(sid.as_str()) {
                        *s = None;
                    }
                }
                done = true;
                if let Some(el) = query(&format!(r#".spell[data-sid="{sid}"]"#)) {
                    let p = center(&el);
                    burst(p.x, p.y, "#7ab8ff", 40, 6.0, 4.0);
                }
                render_spells(g);
            }
        }
        QuestionType::Calc => {
            let hint = t.variant.answer.blanks().first().and_then(|a| a.first()).cloned().unwrap_or_default();
            if let Some(inp) = by_id("rune-0") {
                let n = hint.chars().count();
                let _ = inp.set_attribute("placeholder", &format!("{}…", hint.chars().take(1.max(n.div_ceil(3))).collect::<String>()));
                let p = center(&inp);
                burst(p.x, p.y, "#7ab8ff", 40, 6.0, 4.0);
                let _ = inp.focus();
            }
            done = true;
        }
    }
    if !done {
        return;
    }
    g.run_mut().energy -= SKILL_COST;
    sound::insight();
    update_dock(g);
}

pub fn use_freeze(g: &mut Game) {
    if g.phase != Phase::Ask || g.run().energy < SKILL_COST || now() < g.cur.as_ref().unwrap().frozen_until {
        return;
    }
    g.cur.as_mut().unwrap().frozen_until = now() + FREEZE_SEC * 1000.0;
    g.run_mut().energy -= SKILL_COST;
    sound::freeze();
    vignette("freeze", (FREEZE_SEC * 1000.0) as u64);
    let (w, h) = viewport();
    burst(w / 2.0, h / 2.0, "#9cc4f0", 60, 10.0, 3.0);
    update_dock(g);
}

// ===== 咒語 =====

pub fn place_spell(g: &mut Game, sid: &str) {
    if g.phase != Phase::Ask {
        return;
    }
    let c = g.cur.as_mut().unwrap();
    if c.t.burned.iter().any(|x| x == sid) || (c.dark_until > 0.0 && now() < c.dark_until) {
        return;
    }
    if c.t.variant.kind == QuestionType::Multi {
        if c.t.chosen.iter().any(|x| x == sid) {
            return remove_spell(g, sid);
        }
        c.t.chosen.push(sid.to_string());
    } else {
        if c.t.slots.iter().any(|x| x.as_deref() == Some(sid)) {
            return remove_spell(g, sid);
        }
        let i = c.slot_sel.or_else(|| c.t.slots.iter().position(Option::is_none)).unwrap_or(c.t.slots.len() - 1);
        c.t.slots[i] = Some(sid.to_string());
        c.slot_sel = None;
    }
    c.confirm_until = 0.0;
    if let (Some(el), Some(circle)) = (query(&format!(r#".spell[data-sid="{sid}"]"#)), by_id("circle")) {
        projectile(center(&el), center(&circle), "#ffd25a", 220.0, 0.5, || {});
    }
    sound::place();
    render_spells(g);
    update_core(g);
}

pub fn remove_spell(g: &mut Game, sid: &str) {
    let c = g.cur.as_mut().unwrap();
    c.t.chosen.retain(|x| x != sid);
    for s in c.t.slots.iter_mut() {
        if s.as_deref() == Some(sid) {
            *s = None;
        }
    }
    c.confirm_until = 0.0;
    render_spells(g);
    update_core(g);
}

pub fn orb_click(g: &mut Game, el: &Element) {
    if g.phase != Phase::Ask {
        return;
    }
    if let Some(sid) = el.get_attribute("data-sid") {
        remove_spell(g, &sid);
        sound::select();
    } else if let Some(slot) = el.get_attribute("data-slot").and_then(|s| s.parse::<usize>().ok()) {
        let c = g.cur.as_mut().unwrap();
        c.slot_sel = if c.slot_sel == Some(slot) { None } else { Some(slot) };
        render_orbs(g);
    }
}

pub fn clear_spells(g: &mut Game) {
    let c = g.cur.as_mut().unwrap();
    c.t.chosen.clear();
    for s in c.t.slots.iter_mut() {
        *s = None;
    }
    render_spells(g);
}

// ===== 精靈之泉 =====

pub fn start_spring(g: &mut Game) {
    g.event = Some(Event::Spring);
    g.screen = Screen::Battle;
    render_arena(g);
    let records = g.state.records.get_untracked();
    let Some((kp, v)) = events::pick_hardest(g.run(), &records) else {
        let next = g.run().stage_idx + 1;
        return super::start_stage(g, next, None);
    };
    later(g.id, 300, move |g| begin_turn(g, &kp, &v, false, true, false, false));
}

fn spring_result(g: &mut Game, ok: bool) {
    let Some(hearts) = by_id("hearts") else { return };
    let h = center(&hearts);
    let p = body_center("__spirit");
    events::spring_result(g.run_mut(), ok);
    if ok {
        beam(p, h, "#9ff0d0", 1.2);
        burst(h.x, h.y, "#9ff0d0", 70, 8.0, 4.0);
        sound::win();
        float_text(p.x, p.y - 40.0, "精靈的祝福", "#9ff0d0", 40.0);
        float_text(h.x + 60.0, h.y - 40.0, "攻擊 +20%・生命全滿", "#9ff0d0", 24.0);
    } else {
        beam(p, h, "#6fa8a0", 0.5);
        burst(h.x, h.y, "#6fa8a0", 25, 5.0, 4.0);
        sound::insight();
        float_text(h.x + 50.0, h.y - 40.0, "泉水微微發光：生命 +15", "#9fd4c8", 22.0);
    }
    update_dock(g);
    later(g.id, 900, show_feedback);
}
