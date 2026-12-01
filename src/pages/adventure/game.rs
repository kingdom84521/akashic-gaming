//! 冒險頁的狀態和共用工具。整個冒險畫面由這裡的 Game 控制：
//! 畫面是 Rust 產生的 HTML，點擊和按鍵統一由 mod.rs 的事件分派器交給各個處理函式。
//! 規則和數值都在 models/adventure，這裡只管流程、計時和動畫。

use crate::app::AppState;
use crate::components::effects::dom::{after, by_id};
use crate::components::effects::particles::now;
use crate::models::adventure::events::{EventKind, Potion, Relic, ShopItem};
use crate::models::adventure::run::{Run, Turn};
use crate::models::question_bank::grading::{Grade, Response};
use crate::models::question_bank::{ChoiceOption, Variant};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    /// 序章播放中（畫面清空）
    Prologue,
    Battle,
    Map,
    Event,
    Result,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Ask,
    Anim,
    Feedback,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Full,
    Partial,
    Fail,
}

#[derive(Clone, Debug)]
pub struct TurnResult {
    pub ratio: f64,
    pub per: Vec<bool>,
    pub perfect: bool,
    pub kind: ResultKind,
    pub timeout: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Circle {
    pub angle: f64,
    pub speed: f64,
    pub radius: f64,
    pub casting: bool,
    pub cast_start: f64,
    pub done: bool,
}

/// 正在進行的一招，加上畫面上的計時狀態
pub struct Cur {
    pub t: Turn,
    pub frozen_until: f64,
    pub dark_until: f64,
    pub confirm_until: f64,
    pub last_tick: i64,
    pub confused: bool,
    pub circle: Circle,
    pub slot_sel: Option<usize>,
    pub result: Option<TurnResult>,
}

/// 關卡之間的事件房間
pub enum Event {
    Spring,
    Chest { offer: Vec<Relic>, log: Vec<String>, done: bool },
    Well { log: Vec<String> },
    Shop { stock: Vec<ShopItem>, log: Vec<String> },
    Witch { potions: Vec<Potion>, chosen: Option<usize>, log: Vec<String> },
    Guard(Guard),
}

impl Event {
    pub fn kind(&self) -> EventKind {
        match self {
            Event::Spring => EventKind::Spring,
            Event::Chest { .. } => EventKind::Chest,
            Event::Well { .. } => EventKind::Well,
            Event::Shop { .. } => EventKind::Shop,
            Event::Witch { .. } => EventKind::Witch,
            Event::Guard(_) => EventKind::Guard,
        }
    }
}

/// 古卷守衛：一篇文章、幾道封印（閱讀題），不限時
pub struct Guard {
    pub group: usize,
    pub i: usize,
    pub results: Vec<bool>,
    pub variant: Variant,
    pub options: Vec<ChoiceOption>,
    pub response: Response,
    pub checked: Option<Grade>,
    pub show_text: bool,
    pub scroll: i32,
    pub started: f64,
    pub verdict: Option<crate::models::adventure::events::GuardVerdict>,
    pub log: Vec<String>,
}

pub struct Game {
    pub state: AppState,
    pub id: u32,
    pub screen: Screen,
    pub run: Option<Run>,
    pub cur: Option<Cur>,
    pub phase: Phase,
    /// 教學提示或魔王登場劇情播放中（蓄力暫停）
    pub paused: bool,
    /// 玩家按暫停的時間點（0 表示沒有暫停）
    pub user_pause: f64,
    /// 這次暫停是答題中的「躲進死角」，回來要換招
    pub dodge_swap: bool,
    pub event: Option<Event>,
    pub doors: Option<(usize, [EventKind; 2])>,
    pub scrolls: Vec<String>,
    pub hidden_at: f64,
    pub last_t: f64,
    pub recorded: bool,
}

thread_local! {
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
}

pub fn install(state: AppState) {
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_none() {
            *g = Some(Game {
                state, id: 0, screen: Screen::Home, run: None, cur: None, phase: Phase::Idle, paused: false, user_pause: 0.0,
                dodge_swap: false, event: None, doors: None, scrolls: vec![], hidden_at: 0.0, last_t: now(), recorded: false,
            });
        }
    });
}

/// 對目前的遊戲做事。正在處理別的事（例如從同一個事件裡又被呼叫）時直接略過
pub fn with<R>(f: impl FnOnce(&mut Game) -> R) -> Option<R> {
    GAME.with(|g| g.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

/// 等 ms 毫秒後，如果還是同一局，就執行 f
pub fn later(id: u32, ms: u64, f: impl FnOnce(&mut Game) + 'static) {
    after(ms, move || {
        with(|g| {
            if g.id == id {
                f(g)
            }
        });
    });
}

pub fn set_html(id: &str, html: &str) {
    if let Some(el) = by_id(id) {
        el.set_inner_html(html);
    }
}

pub fn set_text(id: &str, text: &str) {
    if let Some(el) = by_id(id) {
        el.set_text_content(Some(text));
    }
}

/// 冒險頁的根節點（各畫面的 HTML 放在這裡）
pub fn root_html(html: &str) {
    set_html("adv", html);
}

impl Game {
    pub fn run(&self) -> &Run {
        self.run.as_ref().expect("run")
    }
    pub fn run_mut(&mut self) -> &mut Run {
        self.run.as_mut().expect("run")
    }
}
