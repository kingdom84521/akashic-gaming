//! App 本體：上方的分頁列、分頁切換（網址的 #play、#review…），以及各頁共用的狀態。

use crate::components::effects::sound;
use crate::models::answer_records::Records;
use crate::models::question_bank::Bank;
use crate::pages::{adventure::AdventurePage, answer_history::AnswerHistoryPage, question_bank::QuestionBankPage, quick_review::QuickReviewPage, review_heatmap::ReviewHeatmapPage};
use crate::storage;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Adventure,
    QuickReview,
    AnswerHistory,
    ReviewHeatmap,
    QuestionBank,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Adventure, Tab::QuickReview, Tab::AnswerHistory, Tab::ReviewHeatmap, Tab::QuestionBank];
    pub fn hash(self) -> &'static str {
        match self {
            Self::Adventure => "play",
            Self::QuickReview => "review",
            Self::AnswerHistory => "records",
            Self::ReviewHeatmap => "heatmap",
            Self::QuestionBank => "bank",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Adventure => "冒險",
            Self::QuickReview => "快速複習",
            Self::AnswerHistory => "答題紀錄",
            Self::ReviewHeatmap => "複習熱力圖",
            Self::QuestionBank => "題庫",
        }
    }
    fn from_hash(h: &str) -> Tab {
        let h = h.trim_start_matches('#');
        Self::ALL.into_iter().find(|t| t.hash() == h).unwrap_or(Tab::Adventure)
    }
}

/// 各頁共用的狀態。任何一頁改了題庫或紀錄，就會自動存回瀏覽器
#[derive(Clone, Copy)]
pub struct AppState {
    pub bank: RwSignal<Option<Bank>>,
    pub records: RwSignal<Records>,
    pub tab: RwSignal<Tab>,
    /// 右上角的儲存狀態文字
    pub save_note: RwSignal<String>,
    pub sound_on: RwSignal<bool>,
    /// 冒險進行中（切到別的分頁會結束這一局）
    pub in_run: RwSignal<bool>,
    /// 題庫頁要不要顯示「開始冒險前請先匯入題庫」
    pub bank_hint: RwSignal<bool>,
}

pub fn app_state() -> AppState {
    expect_context::<AppState>()
}

fn current_hash() -> String {
    web_sys::window().and_then(|w| w.location().hash().ok()).unwrap_or_default()
}

pub fn go(tab: Tab) {
    if let Some(w) = web_sys::window() {
        let _ = w.location().set_hash(tab.hash());
    }
}

#[component]
pub fn App() -> impl IntoView {
    let can_save = storage::available();
    let state = AppState {
        bank: RwSignal::new(storage::load_bank()),
        records: RwSignal::new(storage::load_records()),
        tab: RwSignal::new(Tab::from_hash(&current_hash())),
        save_note: RwSignal::new(if can_save { "紀錄只存在這個瀏覽器".into() } else { "紀錄無法保存，關閉頁面就會消失".into() }),
        sound_on: RwSignal::new(storage::load_sound()),
        in_run: RwSignal::new(false),
        bank_hint: RwSignal::new(false),
    };
    provide_context(state);
    sound::set_enabled(state.sound_on.get_untracked());

    Effect::new(move |_| crate::components::rich_text::set_bank(state.bank.get()));
    // 存回瀏覽器（第一次執行是剛載入，不用存）
    Effect::new(move |prev: Option<()>| {
        let saved = state.bank.with(|b| storage::save_bank(b.as_ref()));
        if prev.is_some() && can_save && !saved {
            state.save_note.set("題庫太大，這個瀏覽器存不下，關閉頁面後需要重新匯入".into());
        }
    });
    Effect::new(move |prev: Option<()>| {
        let saved = state.records.with(storage::save_records);
        if prev.is_some() && can_save && !saved {
            state.save_note.set("紀錄空間已滿".into());
        }
    });

    // 網址的 # 變了就切分頁
    let on_hash = Closure::<dyn Fn()>::new(move || state.tab.set(Tab::from_hash(&current_hash())));
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("hashchange", on_hash.as_ref().unchecked_ref());
    }
    on_hash.forget();

    let toggle_sound = move |_| {
        let on = !state.sound_on.get();
        state.sound_on.set(on);
        sound::set_enabled(on);
        storage::save_sound(on);
    };

    view! {
        <div id="app">
            <div class="bar">
                <div class="brand">"阿卡西"<span>"圖鑑"</span></div>
                <nav class="tabs" aria-label="頁面">
                    {Tab::ALL
                        .into_iter()
                        .map(|t| {
                            view! {
                                <a href=format!("#{}", t.hash()) data-tab=t.hash() class:on=move || state.tab.get() == t>
                                    {t.label()}
                                </a>
                            }
                        })
                        .collect_view()}
                </nav>
                <div class="spacer"></div>
                <span class="savestate">{move || state.save_note.get()}</span>
                <button class="linkbtn" type="button" on:click=toggle_sound>
                    {move || if state.sound_on.get() { "音效：開" } else { "音效：關" }}
                </button>
            </div>
            <main id="main">
                {move || match state.tab.get() {
                    Tab::Adventure => view! { <AdventurePage/> }.into_any(),
                    Tab::QuickReview => view! { <QuickReviewPage/> }.into_any(),
                    Tab::AnswerHistory => view! { <AnswerHistoryPage/> }.into_any(),
                    Tab::ReviewHeatmap => view! { <ReviewHeatmapPage/> }.into_any(),
                    Tab::QuestionBank => view! { <QuestionBankPage/> }.into_any(),
                }}
            </main>
        </div>
        <canvas id="fx"></canvas>
        <div id="vignette"></div>
    }
}
