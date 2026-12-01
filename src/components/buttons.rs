//! 共用按鈕：複製文字、要按兩次才會執行的危險動作。

use crate::components::effects::dom::after;
use leptos::prelude::*;

fn write_clipboard(text: &str) -> bool {
    let Some(w) = web_sys::window() else { return false };
    let _ = w.navigator().clipboard().write_text(text);
    true
}

/// 按了就把文字複製到剪貼簿，按鈕文字暫時變成「已複製」
#[component]
pub fn CopyButton(#[prop(into)] text: Signal<String>, #[prop(into)] label: String, #[prop(default = "btn")] class: &'static str) -> impl IntoView {
    let shown = RwSignal::new(label.clone());
    let on_click = move |_| {
        let ok = write_clipboard(&text.get_untracked());
        shown.set(if ok { "已複製".into() } else { "請手動複製下方文字".into() });
        let l = label.clone();
        after(1500, move || shown.set(l));
    };
    view! { <button class=class type="button" on:click=on_click>{move || shown.get()}</button> }
}

/// 會蓋掉資料的按鈕：第一次按只會變成「再按一次…」，4 秒內再按才真的執行。
/// need_confirm 為 false 時（例如還沒有題庫可以被蓋掉）按一次就執行
#[component]
pub fn ConfirmButton(
    #[prop(into)] label: String,
    #[prop(into)] confirm_label: Signal<String>,
    #[prop(into, default = Signal::stored(true))] need_confirm: Signal<bool>,
    #[prop(default = "btn")] class: &'static str,
    #[prop(into, default = Signal::stored(false))] disabled: Signal<bool>,
    on_confirm: impl Fn() + 'static,
) -> impl IntoView {
    let armed = RwSignal::new(0u32);
    let on_click = move |_| {
        if !need_confirm.get_untracked() || armed.get_untracked() > 0 {
            armed.set(0);
            on_confirm();
            return;
        }
        let token = js_sys::Math::random().to_bits() as u32 | 1;
        armed.set(token);
        after(4000, move || {
            if armed.get_untracked() == token {
                armed.set(0);
            }
        });
    };
    view! {
        <button class=move || { if armed.get() > 0 { format!("{class} danger") } else { class.to_string() } } type="button" disabled=move || disabled.get() on:click=on_click>
            {move || if armed.get() > 0 { confirm_label.get() } else { label.clone() }}
        </button>
    }
}
