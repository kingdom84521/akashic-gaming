//! 題庫頁：目前的題庫、圖片、待確認的答案、匯入、請 AI 產題庫的 prompt、範例題庫。

mod images;
mod import;
mod prompts;
mod verify;

use crate::app::{app_state, Tab};
use crate::components::buttons::{ConfirmButton, CopyButton};
use crate::models::adventure::rules::PER_STAGE;
use crate::models::question_bank::stats;
use leptos::prelude::*;

#[component]
pub fn QuestionBankPage() -> impl IntoView {
    let state = app_state();
    let current = move || {
        state.bank.get().map(|b| {
            let st = stats(&b);
            let playable = st.single + st.multi + st.fill + st.calc + st.passages;
            let json = b.clone();
            view! {
                <div class="tiles">
                    <div class="tile"><span class="l">"題庫名稱"</span><span class="v" style="font-size:22px">{b.title.clone()}</span><span class="d">{format!("{} 個知識點（怪物）", st.battle_knowledge_points)}</span></div>
                    <div class="tile">
                        <span class="l">"可出題"</span><span class="v">{playable}</span>
                        <span class="d">{format!("單選 {}・多選 {}・填充 {}・計算 {}{}", st.single, st.multi, st.fill, st.calc,
                            if st.passages > 0 { format!("・閱讀 {}（{} 小題）", st.passages, st.reading) } else { String::new() })}</span>
                    </div>
                    <div class="tile"><span class="l">"暫不出題"</span><span class="v">{st.unverified + st.missing_image}</span><span class="d">{format!("待確認答案 {}・缺圖片 {}", st.unverified, st.missing_image)}</span></div>
                    <div class="tile"><span class="l">"關卡數"</span><span class="v">{1.max(((st.battle_knowledge_points as f64 - 1.0) / PER_STAGE as f64).round() as usize)}</span><span class="d">{format!("每關約 {PER_STAGE} 隻怪，最後一關有魔王")}</span></div>
                </div>
                <div class="evbtns" style="margin-top:12px">
                    <a class="btn" href=format!("#{}", Tab::Adventure.hash()) style="text-decoration:none">"開始冒險"</a>
                    <CopyButton class="btn ghost" label="複製目前題庫 JSON" text=Signal::derive(move || serde_json::to_string_pretty(&json).unwrap_or_default())/>
                    <ConfirmButton class="btn ghost" label="清空題庫" confirm_label="再按一次確認清空" on_confirm=move || state.bank.set(None)/>
                </div>
            }
        })
    };
    view! {
        <div class="screen">
            <div class="page">
                <div>
                    <h1>"題庫"</h1>
                    <p class="sub">"遊戲的題目全部來自你匯入的題庫。題庫和答題紀錄都存在這個瀏覽器裡。"</p>
                </div>
                <Show when=move || state.bank_hint.get() && state.bank.with(Option::is_none)>
                    <div class="notice">"開始冒險前，請先匯入題庫。還沒有符合規格的 JSON？用下方的 prompt 請 AI 幫你做，或先載入範例題庫試玩。"</div>
                </Show>
                <div>
                    <h2>"目前的題庫"</h2>
                    {move || current().map(|v| v.into_any()).unwrap_or_else(|| view! { <div class="empty-note">"還沒有題庫。"</div> }.into_any())}
                </div>
                <images::ImageManager/>
                <verify::VerifyList/>
                <import::ImportPanel/>
                <prompts::PromptsPanel/>
            </div>
        </div>
    }
}
