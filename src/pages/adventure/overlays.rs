//! 蓋在畫面上的層：劇情（序章、魔王登場）、章節卡、教學提示、暫停／躲進死角選單。

use leptos::prelude::{Update, WithUntracked};
use super::game::{Game, Phase, Screen};
use crate::components::effects::dom::{after, by_id, document};
use crate::components::effects::particles::now;
use crate::components::effects::sound;
use crate::components::rich_text::esc;
use crate::models::adventure::story;
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

// ===== 劇情 =====

struct Story {
    lines: Vec<String>,
    i: usize,
    keep: bool,
    on_done: Option<Box<dyn FnOnce(HtmlElement)>>,
    el: HtmlElement,
}

thread_local! {
    static STORY: RefCell<Option<Story>> = const { RefCell::new(None) };
    static CHAPTER: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

pub fn story_active() -> bool {
    STORY.with(|s| s.borrow().is_some()) || CHAPTER.with(|c| c.borrow().is_some())
}

fn new_overlay() -> HtmlElement {
    let d: HtmlElement = document().create_element("div").unwrap().dyn_into().unwrap();
    d.set_class_name("story");
    let _ = d.set_attribute("data-act", "story-next");
    let _ = document().body().unwrap().append_child(&d);
    d
}

pub fn fade_out(d: &HtmlElement) {
    let _ = d.class_list().add_1("out");
    let d = d.clone();
    after(650, move || d.remove());
}

/// 整個疊層淡入一次，每句話柔和地浮現（前一句變暗）。
/// keep：結束時不淡出，把疊層交給下一段（例如序章接第一關的章節卡），中間不會露出底下的畫面。
/// auto：每隔 auto 毫秒自動下一句（0 表示要點一下）
pub fn story_scene(lines: Vec<String>, auto: u64, keep: bool, on_done: impl FnOnce(HtmlElement) + 'static) {
    let d = new_overlay();
    d.set_inner_html(&format!(r#"<div class="box"></div>"#));
    STORY.with(|s| *s.borrow_mut() = Some(Story { lines, i: 0, keep, on_done: Some(Box::new(on_done)), el: d.clone() }));
    story_step();
    if auto > 0 {
        fn tick(ms: u64, el: HtmlElement) {
            after(ms, move || {
                let same = STORY.with(|s| s.borrow().as_ref().is_some_and(|x| x.el == el));
                if same {
                    story_step();
                    tick(ms, el);
                }
            });
        }
        tick(auto, d);
    }
}

pub fn story_step() {
    let finished = STORY.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.as_mut()?;
        if st.i >= st.lines.len() {
            return s.take();
        }
        let box_el = st.el.query_selector(".box").ok().flatten()?;
        if let Ok(list) = box_el.query_selector_all(".ln") {
            for i in 0..list.length() {
                if let Some(e) = list.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) {
                    let _ = e.class_list().add_1("past");
                }
            }
        }
        if let Some(n) = box_el.query_selector(".next").ok().flatten() {
            n.remove();
        }
        let line = format!(r#"<div class="ln">{}</div><div class="next">點一下或按 Enter 繼續</div>"#, esc(&st.lines[st.i]));
        let _ = box_el.insert_adjacent_html("beforeend", &line);
        st.i += 1;
        sound::select();
        None
    });
    if let Some(mut st) = finished {
        let el = st.el.clone();
        let done = st.on_done.take();
        if st.keep {
            let _ = el.remove_attribute("data-act");
            if let Some(f) = done {
                f(el);
            }
        } else {
            fade_out(&el);
            after(300, move || {
                if let Some(f) = done {
                    f(el)
                }
            });
        }
    }
}

/// 章節卡：「第 N 關」＋關卡名稱＋一句話。點一下、按 Enter 或 3.4 秒後結束
pub fn chapter_card(overlay: Option<HtmlElement>, stage_no: usize, name: &str, line: &str, on_cover: impl FnOnce() + 'static, on_finish: impl FnOnce() + 'static) {
    let fresh = overlay.is_none();
    let d = overlay.unwrap_or_else(new_overlay);
    let _ = d.set_attribute("data-act", "chapter-next");
    let old = d.query_selector(".box").ok().flatten();
    if let Some(o) = &old {
        let _ = o.class_list().add_1("leave");
    }
    // 疊層已經蓋住（序章接過來的）就馬上切畫面；新的疊層等淡入完成再切
    after(if fresh { 520 } else { 0 }, on_cover);
    let html = format!(r#"<div class="box chapter"><div class="ch-k">第 {stage_no} 關</div><div class="ch-t">{}</div><div class="ln">{}</div></div>"#, esc(name), esc(line));
    let d2 = d.clone();
    after(if old.is_some() { 420 } else { 520 }, move || {
        if !d2.is_connected() {
            return;
        }
        d2.set_inner_html(&html);
        sound::charge();
        let d3 = d2.clone();
        CHAPTER.with(|c| {
            *c.borrow_mut() = Some(Box::new(move || {
                fade_out(&d3);
                on_finish();
            }))
        });
        let d4 = d2.clone();
        after(3400, move || {
            if d4.is_connected() {
                chapter_next();
            }
        });
    });
}

pub fn chapter_next() {
    if let Some(f) = CHAPTER.with(|c| c.borrow_mut().take()) {
        f();
    }
}

/// 冒險被中斷時把疊層全部拿掉
pub fn clear_all() {
    STORY.with(|s| {
        if let Some(st) = s.borrow_mut().take() {
            st.el.remove();
        }
    });
    CHAPTER.with(|c| c.borrow_mut().take());
    for sel in [".story", "#coach", "#pausemenu"] {
        while let Some(e) = document().query_selector(sel).ok().flatten() {
            e.remove();
        }
    }
}

// ===== 教學提示：第一次遇到某個機制時出現，看完再繼續（蓄力暫停） =====

fn coach_text(key: &str) -> (&'static str, &'static str) {
    match key {
        "card" => ("怪物在詠唱", "牠頭上的問題就是牠的招式，蓄力條滿了就會打你。點一張答案牌選中，再點一次（或按 Enter）出牌。越早答對，傷害越高。"),
        "circle" => ("弱點暴露！", "這是放大招的機會。點咒語放進魔法陣（答案可能不只一個），放好後點中央「發動大招」，再點一次確認。全對是普通攻擊的兩倍傷害。"),
        "calc" => ("數字煉成", "這招要自己算。把答案打進數字符文，按 Enter 施放。"),
        "skill" => ("氣集滿了", "右下角的技能可以用了：洞察（Q）燒掉一個錯誤選項，時停（W）讓蓄力停止 6 秒。"),
        _ => ("魔王的詭計", "魔王會用狂暴詠唱（蓄力變快）、混淆（打亂選項）、暗牌（選項先蓋住）來干擾你。"),
    }
}

thread_local! {
    static COACH_T0: RefCell<f64> = const { RefCell::new(0.0) };
}

/// 顯示教學提示。已經看過就回傳 false
pub fn coach(g: &mut Game, key: &str) -> bool {
    if g.user_pause > 0.0 || coach_open() || g.state.records.with_untracked(|r| r.coached.contains_key(key)) {
        return false;
    }
    g.state.records.update(|r| {
        r.coached.insert(key.to_string(), true);
    });
    g.paused = true;
    COACH_T0.with(|t| *t.borrow_mut() = now());
    let (title, text) = coach_text(key);
    let d = document().create_element("div").unwrap();
    d.set_class_name("coach");
    d.set_id("coach");
    d.set_inner_html(&format!(r#"<h4>{title}</h4><p>{text}</p><span class="paused">蓄力暫停中</span><button class="btn ok" type="button" data-act="coach-close">知道了（Enter）</button>"#));
    let _ = document().body().unwrap().append_child(&d);
    true
}

pub fn coach_open() -> bool {
    by_id("coach").is_some()
}

pub fn coach_close(g: &mut Game) {
    if let Some(d) = by_id("coach") {
        d.remove();
    }
    g.paused = false;
    let ms = now() - COACH_T0.with(|t| *t.borrow());
    super::battle::shift_timers(g, ms);
}

// ===== 暫停：題目出現後按暫停＝躲進死角（換招），題目還沒出現時是普通暫停 =====

pub fn pause_menu_html(dodge: bool, dodges_left: u32) -> String {
    let body = if dodge {
        format!(
            r#"<h3>{}</h3><p>{}</p><p class="pzrule">回到戰場時敵人會發現你，<b>換一招攻擊</b>。剛才閃過的那招牠記住了，之後會再用一次，而且有了防備：<b>選項先蓋住、不能完美破招、不算連擊</b>。<br>這一局還能再躲 {dodges_left} 次。</p>
            <button class="btn ok" type="button" data-act="pause-go">回到戰場（P）</button>"#,
            story::DODGE_TITLE,
            story::DODGE_TEXT.join("<br>")
        )
    } else {
        r#"<h3>暫停</h3><p>敵人還沒出手，這次暫停不算次數</p><button class="btn ok" type="button" data-act="pause-go">繼續（P）</button>"#.to_string()
    };
    format!(r#"<div class="box">{body}<button class="btn" type="button" id="pz-quit" data-act="pause-quit">結束這次冒險</button></div>"#)
}

pub fn show_pause_menu(dodge: bool, dodges_left: u32) {
    let d = document().create_element("div").unwrap();
    d.set_class_name("pausemenu");
    d.set_id("pausemenu");
    d.set_inner_html(&pause_menu_html(dodge, dodges_left));
    let _ = document().body().unwrap().append_child(&d);
}

pub fn remove_pause_menu() {
    if let Some(d) = by_id("pausemenu") {
        d.remove();
    }
}

/// 「結束這次冒險」要按兩次（4 秒內）
pub fn arm_quit() -> bool {
    let Some(b) = by_id("pz-quit") else { return false };
    if b.dataset().get("sure").is_some() {
        return true;
    }
    let _ = b.dataset().set("sure", "1");
    let _ = b.class_list().add_1("danger");
    b.set_text_content(Some("再按一次：結束並結算"));
    let b2 = b.clone();
    after(4000, move || {
        if b2.is_connected() {
            let _ = b2.dataset().delete("sure");
            let _ = b2.class_list().remove_1("danger");
            b2.set_text_content(Some("結束這次冒險"));
        }
    });
    false
}

/// 玩家按了暫停（P、右上角的按鈕，或切到別的視窗）
pub fn try_pause(g: &mut Game, auto: bool) {
    if g.screen != Screen::Battle || g.user_pause > 0.0 || g.phase == Phase::End || g.run.is_none() {
        return;
    }
    let asking = g.phase == Phase::Ask && g.cur.is_some();
    if asking {
        let c = g.cur.as_ref().unwrap();
        if c.circle.casting {
            return;
        }
        if let Err(msg) = g.run().can_dodge(&c.t) {
            if !auto {
                let (w, _) = crate::components::effects::dom::viewport();
                let y = by_id("btn-pause").map(|b| b.get_bounding_client_rect().bottom() + 24.0).unwrap_or(80.0);
                crate::components::effects::dom::float_text(w / 2.0, y, msg, "#ff8a73", 18.0);
                sound::tick();
            }
            return;
        }
        let run = g.run.as_mut().unwrap();
        let c = g.cur.as_mut().unwrap();
        run.use_dodge(&mut c.t);
    }
    g.dodge_swap = asking;
    g.user_pause = now();
    sound::select();
    show_pause_menu(asking, g.run().dodges_left);
    super::battle::update_pause_btn(g);
}

pub fn resume(g: &mut Game) {
    if g.user_pause == 0.0 {
        remove_pause_menu();
        return;
    }
    let ms = now() - g.user_pause;
    let swap = g.dodge_swap;
    g.user_pause = 0.0;
    g.dodge_swap = false;
    remove_pause_menu();
    if swap && g.phase == Phase::Ask {
        super::battle::swap_after_dodge(g);
        return;
    }
    super::battle::shift_timers(g, ms);
}
