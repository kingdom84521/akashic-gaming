//! 快速複習：沒有計時、沒有怪物，一題一題作答，答完馬上看正解。作答一樣記進答題紀錄。

use crate::app::{app_state, Tab};
use crate::components::answer_form::{can_check, empty_response, toggle, AnswerForm, Verdict};
use crate::components::empty_bank::EmptyBank;
use crate::components::rich_text::{rich, PassageText};
use crate::models::adventure::run::title_leaks;
use crate::models::answer_records::review_order::{review_pool, ReviewScope};
use crate::models::question_bank::grading::{grade_review, outcome_of, Grade, Response};
use crate::models::question_bank::options_pool::instantiate;
use crate::models::question_bank::{ChoiceOption, KnowledgePoint, QuestionType, Variant};
use crate::models::random::shuffle;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone)]
struct Item {
    kp: KnowledgePoint,
    variant: Variant,
    options: Vec<ChoiceOption>,
}

#[derive(Clone, Copy)]
struct Session {
    items: RwSignal<Vec<Item>>,
    i: RwSignal<usize>,
    response: RwSignal<Response>,
    checked: RwSignal<Option<Grade>>,
    /// 答完的：(第幾題, 得分比例)
    done: RwSignal<Vec<(usize, f64)>>,
    fold_text: RwSignal<bool>,
}

fn prepare(kp: KnowledgePoint, v: Variant) -> Item {
    let variant = instantiate(&v);
    let options = shuffle(variant.options());
    Item { kp, variant, options }
}

#[component]
pub fn QuickReviewPage() -> impl IntoView {
    let state = app_state();
    let scope = RwSignal::new(ReviewScope::Smart);
    let size = RwSignal::new(Some(20usize));
    let started = RwSignal::new(false);
    let s = Session {
        items: RwSignal::new(vec![]),
        i: RwSignal::new(0),
        response: RwSignal::new(Response::default()),
        checked: RwSignal::new(None),
        done: RwSignal::new(vec![]),
        fold_text: RwSignal::new(false),
    };
    let count = move |sc: ReviewScope| state.bank.with(|b| b.as_ref().map(|b| state.records.with(|r| review_pool(b, r, sc).len())).unwrap_or(0));

    let start = move || {
        let Some(b) = state.bank.get_untracked() else { return };
        let mut list = state.records.with_untracked(|r| review_pool(&b, r, scope.get_untracked()));
        if let Some(n) = size.get_untracked() {
            list.truncate(n);
        }
        if list.is_empty() {
            return;
        }
        let items: Vec<Item> = list.into_iter().map(|(k, v)| prepare(k, v)).collect();
        s.response.set(empty_response(&items[0].variant));
        s.items.set(items);
        s.i.set(0);
        s.checked.set(None);
        s.done.set(vec![]);
        started.set(true);
    };
    let check = move || {
        if s.checked.get_untracked().is_some() {
            return;
        }
        let Some(item) = s.items.with_untracked(|it| it.get(s.i.get_untracked()).cloned()) else { return };
        let r = s.response.get_untracked();
        if !can_check(&item.variant, &r) {
            return;
        }
        let g = grade_review(&item.variant, &r);
        let o = outcome_of(&item.variant, g.ratio);
        state.records.update(|rec| rec.record_answer(&item.kp.id, &item.variant.id, item.variant.kind, o, false, 0.0));
        let score = match o {
            crate::models::answer_records::Outcome::Full => 1.0,
            crate::models::answer_records::Outcome::Partial => g.ratio,
            _ => 0.0,
        };
        s.done.update(|d| d.push((s.i.get_untracked(), score)));
        s.checked.set(Some(g));
    };
    let next = move || {
        if s.checked.get_untracked().is_none() {
            return;
        }
        let i = s.i.get_untracked() + 1;
        s.i.set(i);
        s.checked.set(None);
        if let Some(it) = s.items.with_untracked(|x| x.get(i).cloned()) {
            s.response.set(empty_response(&it.variant));
        }
    };
    let quit = move || {
        let i = s.i.get_untracked();
        let answered = s.checked.get_untracked().is_some();
        s.items.update(|it| it.truncate(i + usize::from(answered)));
        if answered {
            s.i.set(i + 1);
        }
        s.checked.set(None);
        if s.done.with_untracked(Vec::is_empty) {
            started.set(false);
        }
    };

    // 鍵盤：Enter 確認／下一題，數字鍵選選項（輸入框裡打字時不算）
    let handle = window_event_listener(leptos::ev::keydown, move |e: web_sys::KeyboardEvent| {
        if state.tab.get_untracked() != Tab::QuickReview || !started.get_untracked() || e.is_composing() {
            return;
        }
        if e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()).is_some() {
            return;
        }
        let Some(item) = s.items.with_untracked(|it| it.get(s.i.get_untracked()).cloned()) else { return };
        if e.key() == "Enter" {
            e.prevent_default();
            if s.checked.get_untracked().is_some() { next() } else { check() }
            return;
        }
        if let Ok(n) = e.key().parse::<usize>() {
            if s.checked.get_untracked().is_none() && n >= 1 && n <= item.options.len() {
                let key = item.options[n - 1].key.clone();
                s.response.update(|r| toggle(&item.variant, r, &key));
            }
        }
    });
    on_cleanup(move || handle.remove());

    let setup = move || {
        let n = count(scope.get());
        let scope_btn = move |sc: ReviewScope, label: &'static str| {
            view! { <button type="button" class:on=move || scope.get() == sc on:click=move |_| scope.set(sc)>{move || format!("{label}（{}）", count(sc))}</button> }
        };
        let size_btn = move |x: Option<usize>| {
            view! {
                <button type="button" class:on=move || size.get() == x on:click=move |_| size.set(x)>
                    {move || match x { Some(k) => format!("{k} 題"), None => format!("全部（{}）", count(scope.get())) }}
                </button>
            }
        };
        let label = if n == 0 { "這個範圍沒有題目".to_string() } else { format!("開始複習（{} 題）", size.get().map(|k| k.min(n)).unwrap_or(n)) };
        view! {
            <div class="screen"><div class="page rv">
                <div><h1>"快速複習"</h1><p class="sub">"沒有計時、沒有怪物，一題一題作答，答完馬上看正解。作答一樣會記進答題紀錄和熱力圖。"</p></div>
                <div class="rvopts">
                    <div>
                        <h2>"範圍"</h2>
                        <div class="toggle" role="group" aria-label="範圍">
                            {scope_btn(ReviewScope::Smart, "全部")}{scope_btn(ReviewScope::Wrong, "答錯過的")}{scope_btn(ReviewScope::New, "沒答過的")}
                        </div>
                        <p class="sub" style="margin-top:6px">"「全部」會先出沒答過的，再出正確率低、比較久沒複習的。"</p>
                    </div>
                    <div>
                        <h2>"題數"</h2>
                        <div class="toggle" role="group" aria-label="題數">{size_btn(Some(10))}{size_btn(Some(20))}{size_btn(Some(50))}{size_btn(None)}</div>
                    </div>
                </div>
                <div class="evbtns"><button class="btn" type="button" id="rv-start" disabled=n == 0 on:click=move |_| start()>{label}</button></div>
            </div></div>
        }
    };

    let finished = move || {
        let items = s.items.get();
        let done = s.done.get();
        let ok = done.iter().filter(|(_, r)| *r >= 1.0).count();
        let total = done.len();
        view! {
            <div class="screen"><div class="page rv">
                <h1>"複習完成"</h1>
                <p class="sub">{format!("共 {total} 題，全對 {ok} 題{}。", if total > ok { format!("，需要再看的 {} 題列在下面", total - ok) } else { String::new() })}</p>
                {done.into_iter().filter(|(_, r)| *r < 1.0).filter_map(|(i, _)| items.get(i).cloned()).map(|it| view! {
                    <div class="ritem">
                        <div class="rq">{rich(&it.variant.question, "timg", false)}</div>
                        <div class="ra">"正解："{rich(&it.variant.answer_text(), "timg", false)}</div>
                        {it.variant.explanation.clone().map(|e| view! { <div class="rx">{rich(&e, "timg", false)}</div> })}
                        <small>{if it.kp.source.is_empty() { it.kp.title.clone() } else { format!("{}・{}", it.kp.title, it.kp.source) }}</small>
                    </div>
                }).collect_view()}
                <div class="evbtns">
                    <button class="btn" type="button" on:click=move |_| started.set(false)>"再複習一輪"</button>
                    <a class="btn ghost" href=format!("#{}", Tab::AnswerHistory.hash()) style="text-decoration:none">"看答題紀錄"</a>
                </div>
            </div></div>
        }
    };

    let question = move || {
        let i = s.i.get();
        let total = s.items.with(Vec::len);
        let item = s.items.with(|it| it[i].clone());
        let v = item.variant.clone();
        let checked: Signal<Option<Grade>> = s.checked.into();
        let header = format!(
            "{}{}{}",
            if s.checked.get().is_none() && title_leaks(&item.kp) { String::new() } else { format!("{}・", item.kp.title) },
            if item.kp.source.is_empty() { String::new() } else { format!("{}・", item.kp.source) },
            v.kind.name()
        );
        let passage = state.bank.with(|b| b.as_ref().and_then(|b| b.passage_of(&v).cloned()));
        let has_choices = v.kind.has_options();
        let last = i + 1 >= total;
        view! {
            <div class="screen"><div class="page rv">
                <div class="rvtop">
                    <span>{format!("{} / {total}", i + 1)}</span>
                    <span class="rvbar"><i style=format!("width:{}%", i as f64 / total as f64 * 100.0)></i></span>
                    <button class="linkbtn" type="button" on:click=move |_| quit()>"結束"</button>
                </div>
                <div class="m">{header}</div>
                {passage.map(|p| view! {
                    <details class="rvpassage" prop:open=move || !s.fold_text.get_untracked() on:toggle=move |ev| {
                        let open = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlDetailsElement>().ok()).map(|d| d.open()).unwrap_or(true);
                        s.fold_text.set(!open);
                    }>
                        <summary>{format!("古文：{}", p.title)}</summary>
                        <div class="gscroll"><div class="ptext"><PassageText passage=p.clone()/></div>
                            {(!p.source.is_empty()).then(|| view! { <small class="attr">{format!("出典：{}", p.source)}</small> })}</div>
                    </details>
                })}
                <div class="rvq">{rich(&v.question, "qimg", true)}</div>
                <AnswerForm variant=v.clone() options=item.options.clone() response=s.response checked=checked on_enter=Callback::new(move |_| check())/>
                {move || s.checked.get().map(|g| view! { <Verdict variant=item.variant.clone() grade=g/> })}
                <div class="evbtns">
                    {move || if s.checked.get().is_some() {
                        view! { <button class="btn" type="button" id="rv-next" on:click=move |_| next()>{if last { "看結果" } else { "下一題" }}</button> }.into_any()
                    } else {
                        let v = v.clone();
                        view! { <button class="btn" type="button" id="rv-check" disabled=move || !s.response.with(|r| can_check(&v, r)) on:click=move |_| check()>"確認答案"</button> }.into_any()
                    }}
                    <span class="keys">{move || format!("Enter {}{}", if s.checked.get().is_some() { "下一題" } else { "確認" }, if has_choices { "・數字鍵選選項" } else { "" })}</span>
                </div>
            </div></div>
        }
    };

    // 換題時把游標放進第一個空格；確認後把焦點移到「下一題」
    Effect::new(move |_| {
        let checked = s.checked.get();
        s.i.track();
        crate::components::effects::dom::after(0, move || {
            let id = if checked.is_some() { "rv-next" } else { "rvin-0" };
            if let Some(el) = crate::components::effects::dom::by_id(id) {
                let _ = el.focus();
            }
        });
    });

    move || {
        if state.bank.with(Option::is_none) {
            return view! { <EmptyBank title="快速複習"/> }.into_any();
        }
        if !started.get() {
            return setup().into_any();
        }
        if s.i.get() >= s.items.with(Vec::len) {
            return finished().into_any();
        }
        let _ = QuestionType::Single;
        question().into_any()
    }
}
