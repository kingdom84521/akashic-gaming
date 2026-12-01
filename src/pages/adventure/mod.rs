//! 冒險：首頁 → 序章 → 每一關（章節卡、戰鬥）→ 關卡之間的兩扇門 → 魔王 → 結算。
//!
//! - game.rs：狀態和共用工具
//! - battle.rs：戰鬥的流程、畫面、技能
//! - overlays.rs：劇情、章節卡、教學提示、暫停／躲進死角
//! - interlude.rs：關卡之間的地圖和事件房間（含古卷守衛）
//! - result.rs：結算畫面

mod battle;
mod game;
mod interlude;
mod overlays;
mod result;

use crate::app::{app_state, go, Tab};
use crate::components::effects::dom::{after, by_id};
use crate::components::effects::particles::now;
use crate::components::effects::sound;
use crate::components::rich_text::esc;
use crate::models::adventure::rules::*;
use crate::models::adventure::run::{EndReason, MonsterStatus, Run};
use crate::models::adventure::story;
use crate::models::answer_records::RunSummary;
use crate::models::clock::now_ms;
use crate::models::question_bank::is_battle_variant;
use game::*;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

pub fn render_home(g: &mut Game) {
    g.screen = Screen::Home;
    let bank = g.state.bank.get_untracked();
    let coached = g.state.records.with_untracked(|r| !r.coached.is_empty());
    root_html(&format!(
        r##"<div class="screen"><div class="title"><div class="inner">
    <div class="tag">{}</div>
    <h1>阿卡西<span>圖鑑</span></h1>
    <p>{}</p>
    <div class="start"><button class="btn" type="button" id="btn-start" data-act="start">開始冒險</button><a class="btn ghost quickrv" href="#review">快速複習</a><span class="keys">建議戴耳機・數字鍵選牌／放咒語・Enter 出牌・空白鍵發動魔法陣・Q 洞察・W 時停・P 暫停</span></div>
    <details><summary>規則一覽（每種玩法第一次遇到時會有提示，看過就不再出現）</summary><ul>
      <li>怪物詠唱就是出題，蓄力條滿了牠就攻擊你。單選 {} 秒、多選 {} 秒、填充 {} 秒、計算 {} 秒。</li>
      <li>單選＝出牌（普通攻擊 {ATTACK}）；計算＝數字煉成（{}）；多選、填充＝怪物露出弱點，用魔法陣放大招（{}）。</li>
      <li>大招部分答對：只有標示「可部分得分」的題目，打出 {ATTACK} × 答對比率的傷害；否則魔法陣碎裂。</li>
      <li>金色虛線前全對是完美破招，傷害 +{PERFECT_BONUS}；連續答對 {CRIT_STREAK} 題後每擊暴擊。</li>
      <li>同一隻怪不會連續出手，一輪最多出手 {MAX_APPEAR} 次，用完就逃走。怪物依題目難度（★）決定血量和攻擊力，題目越少的怪血越少，最難的知識點是魔王。</li>
      <li>答題中按暫停會躲進死角：一局最多 {DODGE_MAX} 次、同一招只能躲一次，回來時敵人會換一招，躲掉的那招之後還會再來。</li>
    </ul><button class="btn ghost" type="button" data-act="recoach" style="font-size:14px;padding:6px 12px;margin-top:6px" {}>重新顯示遊戲指南</button></details>
  </div></div></div>"##,
        match &bank {
            Some(b) => format!("目前題庫：{}", esc(&b.title)),
            None => "還沒有題庫".into(),
        },
        story::HOME_INTRO,
        base_time(crate::models::question_bank::QuestionType::Single),
        base_time(crate::models::question_bank::QuestionType::Multi),
        base_time(crate::models::question_bank::QuestionType::Fill),
        base_time(crate::models::question_bank::QuestionType::Calc),
        ATTACK * 1.5,
        ATTACK * 2.0,
        if coached { "" } else { "disabled" }
    ));
}

fn new_run(g: &mut Game) {
    // 沒有題庫、或可以出題的知識點不到 2 個：跳到題庫頁並提示先匯入
    let bank = g.state.bank.get_untracked();
    let playable = bank.as_ref().map_or(0, |b| b.knowledge_points.iter().filter(|k| k.variants.iter().any(|v| is_battle_variant(b, v))).count());
    let Some(bank) = bank.filter(|_| playable >= 2) else {
        g.state.bank_hint.set(true);
        go(Tab::QuestionBank);
        return;
    };
    let records = g.state.records.get_untracked();
    let Some(run) = Run::new(&bank, &records, None) else { return };
    g.id += 1;
    g.run = Some(run);
    g.cur = None;
    g.phase = Phase::Idle;
    g.paused = false;
    g.user_pause = 0.0;
    g.event = None;
    g.doors = None;
    g.scrolls.clear();
    g.recorded = false;
    g.state.in_run.set(true);
    sound::unlock();
    // 序章期間畫面清空：不留開始畫面、也不先出戰鬥畫面（疊層淡入時底下看得到，會閃出血條）。等疊層完全蓋住才切到戰鬥
    g.screen = Screen::Prologue;
    root_html("");
    let id = g.id;
    overlays::story_scene(story::PROLOGUE.iter().map(|s| s.to_string()).collect(), 0, true, move |ov| {
        with(|g| {
            if g.id == id {
                start_stage(g, 0, Some(ov))
            } else {
                ov.remove()
            }
        });
    });
}

/// 章節卡：疊層完全蓋住畫面後才切到戰鬥畫面（不會先閃出血條），卡片淡出時怪物和介面一起進場
pub fn start_stage(g: &mut Game, i: usize, overlay: Option<HtmlElement>) {
    let id = g.id;
    g.run_mut().start_stage(i);
    g.event = None;
    g.cur = None;
    g.phase = Phase::Idle;
    let is_final = g.run().is_final_stage();
    let st = story::stage(i, is_final);
    overlays::chapter_card(
        overlay,
        i + 1,
        st.name,
        st.line,
        move || {
            with(|g| {
                if g.id != id {
                    return;
                }
                g.screen = Screen::Battle;
                battle::render_arena(g);
                if let Some(a) = by_id("arena") {
                    let _ = a.class_list().add_1("intro");
                }
            });
        },
        move || {
            later(id, 250, move |g| {
                battle::refill(g, true);
                if let Some(a) = by_id("arena") {
                    let _ = a.class_list().remove_1("intro");
                }
                later(id, 900, battle::next_turn);
            });
        },
    );
}

pub fn record_run(g: &mut Game) {
    if g.recorded {
        return;
    }
    g.recorded = true;
    g.state.in_run.set(false);
    let Some(run) = g.run.as_ref() else { return };
    if run.turns == 0 {
        return;
    }
    let summary = RunSummary {
        at: now_ms(),
        mode: run.type_filter.map(|t| serde_json::to_value(t).unwrap().as_str().unwrap().to_string()).unwrap_or_else(|| "all".into()),
        result: run.end_reason.unwrap_or(EndReason::Abandon).key().into(),
        turns: run.turns,
        correct: run.correct,
        perfects: run.perfects,
        ults: run.ults,
        sec: ((now_ms() - run.started_at) / 1000.0).round() as u32,
        dex: run.monsters.values().filter(|m| m.status == MonsterStatus::Defeated).count() as u32,
    };
    g.state.records.update(|r| r.record_run(summary));
}

fn abandon(g: &mut Game) {
    if g.run.is_some() && matches!(g.screen, Screen::Battle | Screen::Map | Screen::Event | Screen::Prologue) {
        record_run(g);
    }
    g.id += 1;
    g.run = None;
    g.cur = None;
    g.user_pause = 0.0;
    g.screen = Screen::Home;
    overlays::clear_all();
}

// ===== 事件分派：所有可以點的東西都帶 data-act =====

fn on_click(target: web_sys::Element) {
    let Ok(Some(el)) = target.closest("[data-act]") else { return };
    let act = el.get_attribute("data-act").unwrap_or_default();
    // 劇情和章節卡不需要遊戲狀態
    match act.as_str() {
        "story-next" => return overlays::story_step(),
        "chapter-next" => return overlays::chapter_next(),
        _ => {}
    }
    with(|g| {
        let disabled = el.has_attribute("disabled");
        if disabled {
            return;
        }
        match act.as_str() {
            "start" => new_run(g),
            "recoach" => {
                g.state.records.update(|r| r.coached.clear());
                el.set_text_content(Some("下一場會重新顯示"));
                let _ = el.set_attribute("disabled", "");
            }
            "coach-close" => overlays::coach_close(g),
            "pause" => overlays::try_pause(g, false),
            "pause-go" => overlays::resume(g),
            "pause-quit" => {
                if overlays::arm_quit() {
                    overlays::remove_pause_menu();
                    g.id += 1;
                    battle::end_run(g, EndReason::Abandon);
                }
            }
            "card" => {
                if let Some(k) = el.get_attribute("data-key") {
                    battle::pick_card(g, &k)
                }
            }
            "play" => battle::submit_card(g),
            "spell" => {
                if let Some(s) = el.get_attribute("data-sid") {
                    battle::place_spell(g, &s)
                }
            }
            "orb" => battle::orb_click(g, &el),
            "core" => battle::core_click(g),
            "insight" => battle::use_insight(g),
            "freeze" => battle::use_freeze(g),
            "again" => new_run(g),
            "home" => {
                abandon(g);
                render_home(g);
            }
            other => interlude::on_act(g, other, &el),
        }
    });
}

fn on_input(target: web_sys::Element) {
    let Some(inp) = target.dyn_ref::<web_sys::HtmlInputElement>() else { return };
    let Some(kind) = inp.get_attribute("data-input") else { return };
    let i: usize = inp.get_attribute("data-i").and_then(|s| s.parse().ok()).unwrap_or(0);
    let val = inp.value();
    with(|g| match kind.as_str() {
        "rune" => {
            if let Some(c) = g.cur.as_mut() {
                if let Some(x) = c.t.inputs.get_mut(i) {
                    *x = val;
                }
            }
            battle::update_play_btn(g);
        }
        _ => interlude::on_input(g, &kind, i, val),
    });
}

fn on_key(e: web_sys::KeyboardEvent) {
    if e.is_composing() {
        return;
    }
    let key = e.key();
    let in_input = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
    if overlays::story_active() {
        if key == "Enter" || key == " " {
            e.prevent_default();
            e.stop_propagation();
            if by_id("coach").is_none() {
                let chapter = web_sys::window().unwrap().document().unwrap().query_selector(r#".story[data-act="chapter-next"]"#).ok().flatten().is_some();
                if chapter { overlays::chapter_next() } else { overlays::story_step() }
            }
        }
        return;
    }
    with(|g| {
        if g.state.tab.get_untracked() != Tab::Adventure {
            return;
        }
        if g.screen == Screen::Event {
            return interlude::on_key(g, &e, in_input.as_ref());
        }
        if g.screen != Screen::Battle || g.run.is_none() {
            return;
        }
        if overlays::coach_open() {
            if g.user_pause == 0.0 && (key == "Enter" || key == "Escape") {
                e.prevent_default();
                overlays::coach_close(g);
            }
            return;
        }
        if (key == "p" || key == "P") && in_input.is_none() {
            e.prevent_default();
            if g.user_pause > 0.0 { overlays::resume(g) } else { overlays::try_pause(g, false) }
            return;
        }
        if g.user_pause > 0.0 {
            if key == "Escape" || key == "Enter" {
                e.prevent_default();
                overlays::resume(g);
            }
            return;
        }
        if g.phase != Phase::Ask || g.paused {
            return;
        }
        if let Some(inp) = in_input {
            // 計算題的數字符文：Enter 施放，空格還沒填就跳到那一格
            if key == "Enter" && inp.get_attribute("data-input").as_deref() == Some("rune") {
                e.prevent_default();
                let empty = g.cur.as_ref().unwrap().t.inputs.iter().position(|x| crate::models::question_bank::grading::norm(x).is_empty());
                match empty {
                    None => battle::submit_card(g),
                    Some(j) => {
                        if let Some(el) = by_id(&format!("rune-{j}")) {
                            let _ = el.focus();
                        }
                    }
                }
            }
            return;
        }
        if key == "q" || key == "Q" {
            return battle::use_insight(g);
        }
        if key == "w" || key == "W" {
            return battle::use_freeze(g);
        }
        let n: usize = key.parse().unwrap_or(0);
        let (kind, cards, spells) = {
            let t = &g.cur.as_ref().unwrap().t;
            (t.variant.kind, t.cards.clone(), t.spells.clone())
        };
        if kind == crate::models::question_bank::QuestionType::Single {
            if n >= 1 && n <= cards.len() {
                e.prevent_default();
                battle::pick_card(g, &cards[n - 1].key);
            } else if key == "Enter" {
                e.prevent_default();
                battle::submit_card(g);
            }
        } else if kind.is_ultimate() {
            if n >= 1 && n <= spells.len() {
                e.prevent_default();
                battle::place_spell(g, &spells[n - 1].id);
            } else if key == " " || key == "Enter" {
                e.prevent_default();
                battle::core_click(g);
            } else if key == "Escape" {
                battle::clear_spells(g);
            }
        }
    });
}

fn game_loop() {
    let alive = with(|g| {
        battle::frame(g);
        g.state.tab.get_untracked() == Tab::Adventure
    })
    .unwrap_or(true);
    if alive {
        request_animation_frame(game_loop);
    }
}


thread_local! {
    static VIS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 切走視窗會自動暫停（照樣算次數）；不能躲時，切走的時間照算，回來直接扣掉。
/// visibilitychange 只發在 document 上，所以掛在 document，整個網站只掛一次
fn watch_visibility() {
    if VIS.with(|v| v.replace(true)) {
        return;
    }
    let cb = wasm_bindgen::closure::Closure::<dyn Fn()>::new(|| {
        with(|g| {
            if g.state.tab.get_untracked() != Tab::Adventure {
                return;
            }
            let hidden = web_sys::window().unwrap().document().unwrap().hidden();
            if hidden {
                overlays::try_pause(g, true);
                g.hidden_at = if g.user_pause == 0.0 && g.phase == Phase::Ask && g.screen == Screen::Battle { now() } else { 0.0 };
                return;
            }
            if g.hidden_at > 0.0 && g.phase == Phase::Ask && g.user_pause == 0.0 {
                let n = now();
                if let Some(c) = g.cur.as_mut() {
                    let frozen = (c.frozen_until.min(n) - g.hidden_at).max(0.0);
                    c.t.left -= ((n - g.hidden_at) - frozen).max(0.0) / 1000.0;
                }
            }
            g.hidden_at = 0.0;
        });
    });
    let doc = web_sys::window().unwrap().document().unwrap();
    let _ = doc.add_event_listener_with_callback("visibilitychange", cb.as_ref().unchecked_ref());
    cb.forget();
}

#[component]
pub fn AdventurePage() -> impl IntoView {
    let state = app_state();
    game::install(state);
    let click = window_event_listener(leptos::ev::click, |e| {
        if let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            sound::unlock();
            on_click(t);
        }
    });
    let input = window_event_listener(leptos::ev::input, |e| {
        if let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            on_input(t);
        }
    });
    let key = window_event_listener(leptos::ev::keydown, on_key);
    let resize = window_event_listener(leptos::ev::resize, |_| battle::fit_stage());
    watch_visibility();
    let blur = window_event_listener(leptos::ev::blur, |_| {
        with(|g| overlays::try_pause(g, true));
    });
    on_cleanup(move || {
        click.remove();
        input.remove();
        key.remove();
        resize.remove();
        blur.remove();
        // 離開冒險分頁＝這一局結束
        with(abandon);
    });
    after(0, move || {
        with(render_home);
        request_animation_frame(game_loop);
    });
    view! { <div id="adv"></div> }
}
