//! 匯入題庫：選檔案或貼 JSON → 格式檢查 → 取代或合併。沒過檢查時產生請 AI 修正的 prompt。

use crate::app::app_state;
use crate::components::buttons::{ConfirmButton, CopyButton};
use crate::components::effects::sound;
use crate::models::question_bank::prompts::fix_request;
use crate::models::question_bank::validate::{parse_error_hint, validate, Issue};
use crate::models::question_bank::{stats, Bank};
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

#[derive(Clone)]
enum Outcome {
    Ok { summary: String, warnings: Vec<Issue> },
    Failed { parse_error: Option<String>, errors: Vec<Issue>, fix: String },
}

/// 把新的題庫接在目前的題庫後面（知識點、圖片、文章、關係都合併）
fn merge(current: &Bank, mut raw: Value) -> Value {
    let cur = serde_json::to_value(current).unwrap();
    let mut out = cur.clone();
    let get_arr = |v: &Value, k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let get_obj = |v: &Value, k: &str| v.get(k).and_then(Value::as_object).cloned().unwrap_or_default();
    let mut kps = get_arr(&cur, "knowledgePoints");
    kps.extend(get_arr(&raw, "knowledgePoints"));
    out["knowledgePoints"] = Value::Array(kps);
    for k in ["images", "passages", "optionCount"] {
        let mut m = get_obj(&cur, k);
        m.extend(get_obj(&raw, k));
        out[k] = Value::Object(m);
    }
    let mut rels = get_arr(&cur, "relations");
    rels.extend(get_arr(&raw, "relations"));
    out["relations"] = Value::Array(rels);
    raw.take();
    out
}

/// 去掉 AI 常加的 ```json 程式碼區塊標記
fn strip_fence(t: &str) -> &str {
    let t = t.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let body = rest.split_once('\n').map(|x| x.1).unwrap_or("");
        return body.trim_end().strip_suffix("```").unwrap_or(body).trim();
    }
    t
}

pub fn summary(b: &Bank) -> String {
    let st = stats(b);
    let playable = st.single + st.multi + st.fill + st.calc + st.passages;
    format!(
        "「{}」{} 個知識點，可出題 {} 題{}{}{}。",
        b.title, st.battle_knowledge_points, playable,
        if st.passages > 0 { format!("（其中閱讀 {} 題，共 {} 小題）", st.passages, st.reading) } else { String::new() },
        if st.unverified > 0 { format!("，{} 題待確認答案", st.unverified) } else { String::new() },
        if st.missing_image > 0 { format!("，{} 題缺圖片（到上方「圖片」上傳後就會出題）", st.missing_image) } else { String::new() },
    )
}

#[component]
pub fn ImportPanel() -> impl IntoView {
    let state = app_state();
    let text = RwSignal::new(String::new());
    let result = RwSignal::new(None::<Outcome>);

    let run_import = move |merge_into: bool| {
        let t = text.get_untracked();
        if t.trim().is_empty() {
            result.set(Some(Outcome::Failed { parse_error: Some("還沒有貼上任何內容".into()), errors: vec![], fix: fix_request(&[], Some("沒有內容")) }));
            return;
        }
        let src = strip_fence(&t).to_string();
        let raw: Value = match serde_json::from_str(&src) {
            Ok(v) => v,
            Err(e) => {
                let pe = parse_error_hint(&src, &e);
                result.set(Some(Outcome::Failed { fix: fix_request(&[], Some(&pe)), parse_error: Some(pe), errors: vec![] }));
                return;
            }
        };
        let raw = match (merge_into, state.bank.get_untracked()) {
            (true, Some(cur)) if raw.get("knowledgePoints").is_some_and(Value::is_array) => merge(&cur, raw),
            _ => raw,
        };
        let r = validate(&raw);
        match r.bank {
            None => result.set(Some(Outcome::Failed { fix: fix_request(&r.errors, None), parse_error: None, errors: r.errors })),
            Some(b) => {
                result.set(Some(Outcome::Ok { summary: summary(&b), warnings: r.warnings }));
                state.bank.set(Some(b));
                text.set(String::new());
                sound::win();
            }
        }
    };

    let on_file = move |ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
        leptos::task::spawn_local(async move {
            if let Ok(v) = JsFuture::from(file.text()).await {
                text.set(v.as_string().unwrap_or_default());
            }
        });
    };

    let result_view = move || {
        result.get().map(|r| match r {
            Outcome::Ok { summary, warnings } => view! {
                <div class="outcome" style="border-left-color:var(--good)">
                    <b style="color:#84d8ad">"匯入成功"</b>"："{summary}
                    {(!warnings.is_empty()).then(|| view! {
                        <details style="margin-top:6px">
                            <summary>{format!("{} 個提醒（不影響遊戲）", warnings.len())}</summary>
                            <ul>{warnings.into_iter().map(|w| view! { <li>{format!("{}：{}", w.path, w.msg)}</li> }).collect_view()}</ul>
                        </details>
                    })}
                </div>
            }.into_any(),
            Outcome::Failed { parse_error, errors, fix } => {
                let n = errors.len();
                let fix_sig = Signal::stored(fix.clone());
                view! {
                    <div class="outcome" style="border-left-color:var(--seal)">
                        <b style="color:#ff8a73">"沒有通過格式檢查"</b>
                        {match parse_error {
                            Some(pe) => format!("：JSON 解析失敗。{pe}").into_any(),
                            None => view! {
                                {format!("，共 {n} 個錯誤：")}
                                <ul>
                                    {errors.into_iter().take(12).map(|e| view! { <li>{format!("{}：{}", e.path, e.msg)}</li> }).collect_view()}
                                    {(n > 12).then(|| view! { <li>{format!("…還有 {} 個", n - 12)}</li> })}
                                </ul>
                            }.into_any(),
                        }}
                        <div style="display:grid;gap:8px;margin-top:8px">
                            <p style="margin:0">"把下面這段整理好的修正請求，連同你的 JSON 一起貼給 AI，請它修正："</p>
                            <div class="evbtns"><CopyButton label="複製修正請求" text=fix_sig/></div>
                            <details><summary>"查看修正請求全文"</summary><textarea readonly rows="8" style="width:100%;margin-top:6px">{fix}</textarea></details>
                        </div>
                    </div>
                }.into_any()
            }
        })
    };

    let has_bank = Signal::derive(move || state.bank.with(Option::is_some));
    let replace_label = Signal::derive(move || state.bank.with(|b| b.as_ref().map(|b| format!("再按一次：取代目前的「{}」", b.title)).unwrap_or_default()));

    view! {
        <div>
            <h2>"匯入題庫 JSON"</h2>
            <div style="display:grid;gap:10px">
                <label class="sub" for="bank-file">"選擇 .json 檔，或直接把 JSON 貼進下方"</label>
                <input type="file" id="bank-file" accept=".json,application/json,text/plain" on:change=on_file/>
                <textarea id="bank-text" rows="8" style="width:100%" placeholder="{\"schemaVersion\": 1, \"title\": \"...\", \"knowledgePoints\": [ ... ]}"
                    prop:value=move || text.get() on:input=move |ev| text.set(event_target_value(&ev))></textarea>
                <div class="evbtns">
                    <ConfirmButton label="檢查並匯入（取代目前題庫）" confirm_label=replace_label need_confirm=has_bank on_confirm=move || run_import(false)/>
                    <button class="btn ghost" type="button" disabled=move || !has_bank.get() on:click=move |_| run_import(true)>"檢查並合併到目前題庫"</button>
                </div>
                {result_view}
            </div>
        </div>
    }
}
