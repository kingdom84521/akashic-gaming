//! 不限時的作答區（快速複習、古卷守衛共用）：選項按鈕或填空輸入框，確認後就地標示對錯。

use crate::components::effects::sound;
use crate::components::rich_text::rich;
use crate::models::question_bank::grading::{norm, Grade, Response};
use crate::models::question_bank::{ChoiceOption, QuestionType, Variant};
use leptos::prelude::*;

/// 能不能按「確認」：選擇題至少選一個，填空每格都要有字
pub fn can_check(v: &Variant, r: &Response) -> bool {
    if v.kind.has_options() { !r.chosen.is_empty() } else { r.blanks.iter().all(|x| !norm(x).is_empty()) }
}

pub fn empty_response(v: &Variant) -> Response {
    Response { chosen: vec![], blanks: if v.kind.has_options() { vec![] } else { vec![String::new(); v.answer.len()] } }
}

/// 選一個選項（單選換掉、多選切換）
pub fn toggle(v: &Variant, r: &mut Response, key: &str) {
    sound::select();
    if v.kind == QuestionType::Single {
        r.chosen = vec![key.to_string()];
    } else if let Some(i) = r.chosen.iter().position(|k| k == key) {
        r.chosen.remove(i);
    } else {
        r.chosen.push(key.to_string());
    }
}

#[component]
pub fn AnswerForm(
    variant: Variant,
    /// 選項的顯示順序（已打亂）
    options: Vec<ChoiceOption>,
    response: RwSignal<Response>,
    checked: Signal<Option<Grade>>,
    /// 最後一格按 Enter 時
    on_enter: Callback<()>,
    #[prop(default = "rvin")] id_prefix: &'static str,
) -> impl IntoView {
    let v = variant;
    if v.kind.has_options() {
        let multi = v.kind == QuestionType::Multi;
        let answer = v.answer.keys().to_vec();
        let vv = v.clone();
        let buttons = options
            .into_iter()
            .enumerate()
            .map(|(i, o)| {
                let key = o.key.clone();
                let key2 = key.clone();
                let is_ans = answer.contains(&key);
                let vv = vv.clone();
                let cls = move || {
                    let sel = response.with(|r| r.chosen.contains(&key));
                    let c = match checked.get() {
                        Some(_) if is_ans && sel => "right",
                        Some(_) if sel => "wrong",
                        Some(_) if is_ans => "missed",
                        Some(_) => "",
                        None if sel => "sel",
                        None => "",
                    };
                    format!("rvc {c}")
                };
                let mark = {
                    let k = key2.clone();
                    move || if multi { if response.with(|r| r.chosen.contains(&k)) { "☑".to_string() } else { "☐".to_string() } } else { (i + 1).to_string() }
                };
                view! {
                    <button type="button" class=cls data-key=key2.clone() disabled=move || checked.get().is_some()
                        on:click=move |_| { if checked.get_untracked().is_none() { response.update(|r| toggle(&vv, r, &key2)); } }>
                        <span class="rk">{mark}</span><span>{rich(&o.text, "cimg", false)}</span>
                    </button>
                }
            })
            .collect_view();
        view! {
            <div class="rvchoices">{buttons}</div>
            {multi.then(|| view! { <p class="sub">"可以選多個"</p> })}
        }
        .into_any()
    } else {
        let n = v.answer.len();
        let calc = v.kind == QuestionType::Calc;
        let unordered = v.unordered;
        let blanks = v
            .answer
            .blanks()
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, alts)| {
                let cls = move || match checked.get() {
                    Some(g) if g.per_blank.get(i).copied().unwrap_or(false) => "rvb right",
                    Some(_) => "rvb wrong",
                    None => "rvb",
                };
                let first = alts.first().cloned().unwrap_or_default();
                view! {
                    <label class=cls>
                        <span>{if n > 1 { format!("空格 {}", i + 1) } else { "答案".into() }}</span>
                        <input id=format!("{id_prefix}-{i}") autocomplete="off" inputmode={if calc { "decimal" } else { "text" }}
                            prop:value=move || response.with(|r| r.blanks.get(i).cloned().unwrap_or_default())
                            disabled=move || checked.get().is_some()
                            on:input=move |ev| response.update(|r| if let Some(b) = r.blanks.get_mut(i) { *b = event_target_value(&ev) })
                            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                                if ev.is_composing() || ev.key() != "Enter" { return; }
                                ev.prevent_default();
                                let empty = response.with_untracked(|r| r.blanks.iter().position(|x| norm(x).is_empty()));
                                match empty {
                                    None => on_enter.run(()),
                                    Some(j) => if let Some(el) = crate::components::effects::dom::by_id(&format!("{id_prefix}-{j}")) { let _ = el.focus(); },
                                }
                            }/>
                        {move || checked.get().filter(|g| !g.per_blank.get(i).copied().unwrap_or(false) && !unordered).map(|_| view! { <em>"正解："{rich(&first, "timg", false)}</em> })}
                    </label>
                }
            })
            .collect_view();
        view! {
            <div class="rvblanks">{blanks}</div>
            {unordered.then(|| view! { <p class="sub">"空格順序不限"</p> })}
        }
        .into_any()
    }
}

/// 確認後的評語：答對／部分答對／答錯，加上正解和解析
#[component]
pub fn Verdict(variant: Variant, grade: Grade, #[prop(default = false)] guard: bool) -> impl IntoView {
    let ok = grade.ratio >= 1.0;
    let part = !ok && grade.ratio > 0.0 && variant.allows_partial() && !guard;
    let (cls, title) = if guard {
        if ok { ("ok", "封印解開了".to_string()) } else { ("ng", "封印裂了一道縫，但沒有打開".to_string()) }
    } else if ok {
        ("ok", "答對".into())
    } else if part {
        ("part", format!("部分答對（{}%）", (grade.ratio * 100.0).round()))
    } else {
        ("ng", "答錯".into())
    };
    view! {
        <div class=format!("rvverdict {cls}")>
            <b>{title}</b>
            {(!ok).then(|| view! { <div>"正解："{rich(&variant.answer_text(), "timg", false)}</div> })}
            {variant.explanation.clone().map(|e| view! { <div class="m">{rich(&e, "timg", false)}</div> })}
        </div>
    }
}
