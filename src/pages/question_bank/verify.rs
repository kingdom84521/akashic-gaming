//! 待確認答案：AI 不確定的題目先不出題，使用者看過答案後再開放。

use crate::app::app_state;
use crate::components::buttons::ConfirmButton;
use crate::components::effects::sound;
use crate::components::rich_text::{rich, PassageText};
use leptos::prelude::*;

#[component]
pub fn VerifyList() -> impl IntoView {
    let state = app_state();
    let verify = move |id: Option<String>| {
        state.bank.update(|b| {
            if let Some(b) = b {
                for k in &mut b.knowledge_points {
                    for v in &mut k.variants {
                        if id.as_ref().is_none_or(|i| i == &v.id) {
                            v.unverified = false;
                        }
                    }
                }
            }
        });
        sound::place();
    };
    move || {
        let b = state.bank.get()?;
        let list: Vec<_> = b.all_variants().filter(|(_, v)| v.unverified).map(|(k, v)| (k.clone(), v.clone())).collect();
        if list.is_empty() {
            return None;
        }
        let n = list.len();
        let mut shown_passages = vec![];
        let items = list
            .into_iter()
            .map(|(k, v)| {
                let passage = b.passage_of(&v).filter(|_| !shown_passages.contains(&v.passage)).cloned();
                shown_passages.push(v.passage.clone());
                let keys = v.answer.keys().to_vec();
                let answer = if v.kind.has_options() {
                    view! {
                        <ul class="vopts">
                            {v.options().iter().map(|o| {
                                let ans = keys.contains(&o.key);
                                view! { <li class:ans=ans><b>{o.key.clone()}</b>" "{rich(&o.text, "timg", false)}{ans.then_some(" ← 標示的答案")}</li> }
                            }).collect_view()}
                        </ul>
                    }.into_any()
                } else {
                    view! { <div class="vopts">"標示的答案："{v.answer.blanks().iter().map(|a| view! { <b>{rich(&a.join(" ／ "), "timg", false)}</b>" " }).collect_view()}</div> }.into_any()
                };
                let id = v.id.clone();
                view! {
                    <div class="ritem">
                        {passage.map(|p| view! {
                            <details><summary>{format!("古文：{}", p.title)}</summary>
                                <div class="gscroll"><div class="ptext"><PassageText passage=p.clone()/></div><small class="attr">{format!("出典：{}", p.source)}</small></div>
                            </details>
                        })}
                        <small>{format!("{}・{}・{}", k.title, v.kind.name(), v.id)}</small>
                        <div class="rq">{rich(&v.question, "timg", true)}</div>
                        {answer}
                        {v.explanation.as_ref().map(|e| view! { <div class="rx">{rich(e, "timg", false)}</div> })}
                        <div class="evbtns"><button class="btn ghost" type="button" on:click=move |_| verify(Some(id.clone()))>"答案沒問題，開放出題"</button></div>
                    </div>
                }
            })
            .collect_view();
        Some(view! {
            <div>
                <h2>{format!("待確認答案（{n} 題）")}</h2>
                <p class="sub" style="margin-bottom:10px">"這些題目的答案被標成「不確定」，暫時不會出題。看過題目和標示的答案，確定沒問題再按「開放出題」。答案有錯的話，請改 JSON 後重新匯入。"</p>
                <div class="vlist">{items}</div>
                {(n > 1).then(|| view! {
                    <div class="evbtns" style="margin-top:10px">
                        <ConfirmButton class="btn ghost" label="全部開放出題" confirm_label="再按一次：全部開放出題" on_confirm=move || verify(None)/>
                    </div>
                })}
            </div>
        })
    }
}
