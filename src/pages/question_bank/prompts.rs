//! 還沒有題庫時：請 AI 產題庫的 prompt、格式規格、範例題庫。

use super::import::summary;
use crate::app::app_state;
use crate::components::buttons::{ConfirmButton, CopyButton};
use crate::models::question_bank::prompts::{from_existing_questions, from_study_material, BANK_FORMAT};
use crate::models::question_bank::validate::validate;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// 放在網站 sample-banks/ 底下的範例題庫
const SAMPLES: [(&str, &str); 4] = [
    ("common-knowledge.json", "常識題（試玩用）"),
    ("jlpt-n5.json", "JLPT N5 言語知識＋讀解"),
    ("jlpt-n1.json", "JLPT N1 言語知識＋讀解"),
    ("nutrition-ch1.json", "營養學第一章"),
];

async fn fetch_text(url: &str) -> Option<String> {
    let w = web_sys::window()?;
    let resp: web_sys::Response = JsFuture::from(w.fetch_with_str(url)).await.ok()?.dyn_into().ok()?;
    if !resp.ok() {
        return None;
    }
    JsFuture::from(resp.text().ok()?).await.ok()?.as_string()
}

#[component]
pub fn PromptsPanel() -> impl IntoView {
    let state = app_state();
    let note = RwSignal::new(String::new());
    let has_bank = Signal::derive(move || state.bank.with(Option::is_some));
    let load_sample = move |file: &'static str, name: &'static str| {
        note.set(format!("正在載入「{name}」……"));
        leptos::task::spawn_local(async move {
            let Some(t) = fetch_text(&format!("sample-banks/{file}")).await else {
                note.set("範例題庫載入失敗，請確認網路連線後再試一次".into());
                return;
            };
            match serde_json::from_str(&t).ok().and_then(|raw| validate(&raw).bank) {
                Some(b) => {
                    note.set(format!("已載入範例題庫：{}", summary(&b)));
                    state.bank.set(Some(b));
                }
                None => note.set("範例題庫的格式有問題，請回報給作者".into()),
            }
        });
    };
    view! {
        <div>
            <h2>"還沒有符合格式的 JSON？"</h2>
            <p class="sub" style="margin-bottom:12px">"依你手上有的東西選一段 prompt，複製後貼給 ChatGPT、Claude 等 AI，再把你的資料貼在最後面。AI 回傳的 JSON 貼回上面匯入即可。"</p>
            <div class="doors">
                <div class="door" style="cursor:default">
                    <span class="glyph">"題"</span><h3>"我已經有題目，但不是這個格式"</h3>
                    <p>"考古題、題本、老師給的練習題……AI 會照原題轉換、依概念分組，不會自己加題。"</p>
                    <div class="evbtns"><CopyButton label="複製 prompt" text=Signal::stored(from_existing_questions())/></div>
                    <details><summary>"查看全文"</summary><textarea readonly rows="10" style="width:100%;margin-top:6px">{from_existing_questions()}</textarea></details>
                </div>
                <div class="door" style="cursor:default">
                    <span class="glyph">"書"</span><h3>"我只有課本或講義，還沒有題目"</h3>
                    <p>"AI 會先拆出知識點，依每個知識點的判別軸出題，答案都要能在你的資料裡找到根據。"</p>
                    <div class="evbtns"><CopyButton label="複製 prompt" text=Signal::stored(from_study_material())/></div>
                    <details><summary>"查看全文"</summary><textarea readonly rows="10" style="width:100%;margin-top:6px">{from_study_material()}</textarea></details>
                </div>
            </div>
        </div>
        <div>
            <h2>"格式規格"</h2>
            <details><summary>"展開 JSON 規格與範例"</summary><textarea readonly rows="18" style="width:100%;margin-top:6px">{BANK_FORMAT}</textarea></details>
            <div class="evbtns" style="margin-top:10px"><CopyButton class="btn ghost" label="複製規格" text=Signal::stored(BANK_FORMAT.to_string())/></div>
        </div>
        <div>
            <h2>"範例題庫"</h2>
            <p class="sub" style="margin-bottom:10px">"先用現成的題庫試玩。會取代目前的題庫（作答紀錄不受影響）。"</p>
            <div class="evbtns">
                {SAMPLES.into_iter().map(|(file, name)| {
                    let confirm = Signal::derive(move || state.bank.with(|b| b.as_ref().map(|b| format!("再按一次：取代「{}」", b.title)).unwrap_or_default()));
                    view! { <ConfirmButton class="btn ghost" label=name confirm_label=confirm need_confirm=has_bank on_confirm=move || load_sample(file, name)/> }
                }).collect_view()}
            </div>
            <Show when=move || !note.get().is_empty()><p class="sub" style="margin-top:8px">{move || note.get()}</p></Show>
        </div>
    }
}
