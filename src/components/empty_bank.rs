//! 還沒有題庫時各頁顯示的提示。

use crate::app::Tab;
use leptos::prelude::*;

#[component]
pub fn EmptyBank(title: &'static str) -> impl IntoView {
    view! {
        <div class="screen"><div class="page">
            <h1>{title}</h1>
            <div class="empty-note">"還沒有題庫。"<a href=format!("#{}", Tab::QuestionBank.hash()) style="color:var(--gold)">"到題庫頁匯入"</a>"之後，這裡會顯示每一題的紀錄。"</div>
        </div></div>
    }
}
