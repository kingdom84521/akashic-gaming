//! 答題紀錄：整體統計、最需要複習的題目、每一題的作答紀錄、最近的冒險。不顯示答案，也不列沒作答過的題目。

use crate::app::app_state;
use crate::components::empty_bank::EmptyBank;
use crate::components::rich_text::rich;
use crate::models::answer_records::{Outcome, QuestionRecord};
use leptos::prelude::*;

pub fn fmt_time(t: f64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(t));
    format!("{}/{} {:02}:{:02}", d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes())
}

fn outcome_class(o: Outcome) -> &'static str {
    match o {
        Outcome::Full => "full",
        Outcome::Partial => "partial",
        Outcome::Fail => "fail",
        Outcome::Timeout => "timeout",
    }
}

/// 最近 10 次的小圓點
pub fn dots(q: Option<&QuestionRecord>) -> AnyView {
    match q {
        None => view! { <span style="color:#59607a">"—"</span> }.into_any(),
        Some(q) => view! {
            <span class="dots">
                {q.last.iter().map(|a| view! { <i class=format!("dot {}", outcome_class(a.r)) title=format!("{} {}", fmt_time(a.t), a.r.label())></i> }).collect_view()}
            </span>
        }
        .into_any(),
    }
}

/// 越常答錯、最近一次沒全對的，越需要複習
fn weakness(q: &QuestionRecord) -> f64 {
    let wrong = (q.fail + q.timeout) as f64 + q.partial as f64 * 0.5;
    let last_bad = q.last.last().is_some_and(|a| a.r != Outcome::Full);
    wrong / q.n as f64 + if last_bad { 0.5 } else { 0.0 }
}

fn result_name(r: &str) -> &str {
    match r {
        "clear" => "討伐成功",
        "defeat" => "倒下",
        "bossEscaped" => "魔王逃走",
        "abandon" => "中途離開",
        other => other,
    }
}

fn mode_name(m: &str) -> &str {
    match m {
        "all" => "全部題型",
        "single" => "只打單選",
        "multi" => "只打多選",
        "fill" => "只打填充",
        "calc" => "只打計算",
        other => other,
    }
}

#[component]
pub fn AnswerHistoryPage() -> impl IntoView {
    let state = app_state();
    move || {
        let Some(bank) = state.bank.get() else { return view! { <EmptyBank title="答題紀錄"/> }.into_any() };
        let records = state.records.get();
        let all: Vec<_> = bank.all_variants().filter(|(_, v)| !v.unverified).collect();
        let seen: Vec<_> = all.iter().filter(|(_, v)| records.q.contains_key(&v.id)).cloned().collect();
        let (mut n, mut correct, mut perfect) = (0u32, 0.0f64, 0u32);
        for (_, v) in &seen {
            let q = &records.q[&v.id];
            n += q.n;
            correct += q.full as f64 + q.partial as f64 * 0.5;
            perfect += q.perfect;
        }
        let pct = |x: f64| if n > 0 { format!("{}%", (x / n as f64 * 100.0).round()) } else { "—".into() };
        let coverage = if all.is_empty() { 0.0 } else { seen.len() as f64 / all.len() as f64 * 100.0 };
        let runs = records.runs.list.clone();

        let mut weak: Vec<_> = seen.iter().map(|(k, v)| (weakness(&records.q[&v.id]), *k, *v)).filter(|x| x.0 > 0.0).collect();
        weak.sort_by(|a, b| b.0.total_cmp(&a.0));
        weak.truncate(6);
        let weak_view = if weak.is_empty() {
            view! { <div class="empty-note">"還沒有答錯或部分對的題目。"</div> }.into_any()
        } else {
            view! {
                <table class="rec">
                    <thead><tr><th>"題目"</th><th>"所屬範圍"</th><th class="num">"正確率"</th><th>"最近 10 次"</th></tr></thead>
                    <tbody>
                        {weak.into_iter().map(|(_, k, v)| {
                            let q = &records.q[&v.id];
                            view! {
                                <tr>
                                    <td class="q">{rich(&v.question, "timg", false)}</td>
                                    <td data-l="範圍">{k.title.clone()}{(!k.source.is_empty()).then(|| view! { <span style="color:var(--muted);font-size:13px">{format!("・{}", k.source)}</span> })}</td>
                                    <td class="num" data-l="正確率">{format!("{}%", (q.correct_rate().unwrap_or(0.0) * 100.0).round())}</td>
                                    <td>{dots(Some(q))}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            }
            .into_any()
        };

        let rows: Vec<AnyView> = bank
            .knowledge_points
            .iter()
            .filter_map(|k| {
                let vs: Vec<_> = k.variants.iter().filter(|v| records.q.contains_key(&v.id)).collect();
                if vs.is_empty() {
                    return None;
                }
                Some(view! {
                    <tr class="kprow"><td colspan="6">{k.title.clone()}
                        <span style="font-family:var(--body);font-weight:400;color:var(--muted);font-size:13px">{if k.source.is_empty() { String::new() } else { format!("　出處：{}", k.source) }}</span>
                    </td></tr>
                    {vs.into_iter().map(|v| {
                        let q = &records.q[&v.id];
                        view! {
                            <tr>
                                <td class="q">{rich(&v.question, "timg", false)}</td>
                                <td>{v.kind.name()}</td>
                                <td class="num" data-l="作答">{format!("{} 次", q.n)}</td>
                                <td class="num" data-l="結果">{format!("答對 {}・答錯 {}{}", q.full, q.fail + q.timeout, if q.partial > 0 { format!("・部分對 {}", q.partial) } else { String::new() })}</td>
                                <td class="wide">{dots(Some(q))}</td>
                                <td class="num wide" style="color:var(--muted)" data-l="最後作答">{fmt_time(q.last_at)}</td>
                            </tr>
                        }
                    }).collect_view()}
                }
                .into_any())
            })
            .collect();
        let rows_view = if rows.is_empty() {
            view! { <div class="empty-note">"還沒有作答紀錄。打一場冒險之後，答過的題目會出現在這裡。"</div> }.into_any()
        } else {
            view! {
                <table class="rec">
                    <thead><tr><th>"題目"</th><th>"題型"</th><th class="num">"作答"</th><th class="num">"結果"</th><th>"最近 10 次"</th><th class="num">"最後作答"</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            }
            .into_any()
        };

        let runs_view = if runs.is_empty() {
            view! { <div class="empty-note">"還沒有冒險紀錄。"</div> }.into_any()
        } else {
            view! {
                <div class="runs">
                    {runs.iter().rev().take(10).map(|r| {
                        let cls = match r.result.as_str() { "clear" => "res win", "defeat" => "res lose", _ => "res" };
                        view! {
                            <div class="runrow">
                                <span class="t">{fmt_time(r.at)}</span>
                                <span class=cls>{result_name(&r.result).to_string()}</span>
                                <span>{format!("{}・{} 回合・答對 {}・收服 {}", mode_name(&r.mode), r.turns, r.correct, r.dex)}</span>
                                <span class="n">{format!("{} 分 {} 秒", r.sec / 60, r.sec % 60)}</span>
                            </div>
                        }
                    }).collect_view()}
                </div>
            }
            .into_any()
        };

        view! {
            <div class="screen"><div class="page">
                <div><h1>"答題紀錄"</h1><p class="sub">"每一次作答都會記下來，包含援軍與魔王的題目。時間到沒有作答的不算。"</p></div>
                <div class="tiles">
                    <div class="tile"><span class="l">"作答次數"</span><span class="v">{n}</span><span class="d">{format!("共 {} 次冒險", runs.len())}</span></div>
                    <div class="tile"><span class="l">"整體正確率"</span><span class="v">{pct(correct)}</span><span class="d">"部分對以半題計"</span></div>
                    <div class="tile"><span class="l">"題目覆蓋率"</span><span class="v">{format!("{}%", coverage.round())}</span><span class="d">{format!("{} / {} 題至少作答過一次", seen.len(), all.len())}</span></div>
                    <div class="tile"><span class="l">"完美破招"</span><span class="v">{pct(perfect as f64)}</span><span class="d">"在蓄力前段就答對的比例"</span></div>
                </div>
                <div><h2>"最需要複習"</h2>{weak_view}</div>
                <div>
                    <h2>"答過的題目"</h2>
                    <div class="legend" style="margin-bottom:10px">
                        <span><i class="dot full"></i>"全對"</span><span><i class="dot partial"></i>"部分對"</span><span><i class="dot fail"></i>"答錯"</span><span>"正確率：部分對以半題計"</span>
                    </div>
                    <div class="scrollx">{rows_view}</div>
                </div>
                <div><h2>"最近的冒險"</h2>{runs_view}</div>
            </div></div>
        }
        .into_any()
    }
}
