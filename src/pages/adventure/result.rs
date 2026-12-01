//! 結算：這一局的成績、收進圖鑑的、逃走的、答錯的題目（含正解和解析）。

use super::game::*;
use crate::components::rich_text::{esc, rich_html};
use crate::models::adventure::run::{EndReason, MonsterStatus};
use crate::models::adventure::story;

pub fn render_result(g: &mut Game) {
    let run = g.run();
    let reason = run.end_reason.unwrap_or(EndReason::Abandon);
    let mut defeated = vec![];
    let mut rest = vec![];
    for (id, m) in &run.monsters {
        let k = run.kp(id);
        if m.status == MonsterStatus::Defeated { defeated.push((m, k)) } else { rest.push((m, k)) }
    }
    let title = match reason {
        EndReason::Defeat => "你倒下了",
        EndReason::Clear => "魔王討伐成功",
        EndReason::BossEscaped => "魔王逃走了",
        EndReason::Abandon => "冒險中斷",
    };
    let epilogue = match reason {
        EndReason::Clear => story::clear(defeated.len()),
        EndReason::BossEscaped => story::BOSS_ESCAPED.into(),
        EndReason::Defeat => story::DEFEAT.into(),
        EndReason::Abandon => "你離開了紀錄。寫回去的頁面都還在，下次再從入口出發。".into(),
    };
    let dex: String = defeated
        .iter()
        .map(|(m, k)| format!(r#"<div class="entry"><b>{}{}</b><small>出處：{}</small></div>"#, esc(&k.title), if m.boss { "（魔王）" } else { "" }, esc(&k.source)))
        .collect();
    let esc_list: String = rest
        .iter()
        .map(|(m, k)| format!(r#"<div class="entry esc"><b>{}</b><small>出手 {} 次・出處：{}</small></div>"#, esc(&k.title), m.appear, esc(&k.source)))
        .collect();
    let mistakes: String = run
        .mistakes
        .iter()
        .map(|x| {
            format!(
                r#"<div class="ritem"><div class="rq">{}</div><div class="ra">正解：{}{}</div>{}<small>{}・出處：{}</small></div>"#,
                rich_html(&x.question, "timg", false),
                rich_html(&x.answer_text, "timg", false),
                if x.timeout { "<span>（時間到）</span>" } else { "" },
                x.explanation.as_ref().map(|e| format!(r#"<div class="rx">{}</div>"#, rich_html(e, "timg", false))).unwrap_or_default(),
                esc(&x.title),
                esc(&x.source)
            )
        })
        .collect();
    let empty = |s: &str| format!(r#"<span style="color:var(--muted)">{s}</span>"#);
    root_html(&format!(
        r##"<div class="screen"><div class="result">
    <h1>{title}</h1>
    <p class="epilogue">{}</p>
    <p style="margin:0;color:#c9cddb">共 {} 回合，答對 {} 次（完美 {} 次、大招 {} 次），最高 {} 連擊。</p>
    <div><h2 style="font-family:var(--display);font-size:20px;margin:0 0 10px">收進圖鑑（{}）</h2><div class="dex">{}</div></div>
    <div><h2 style="font-family:var(--display);font-size:20px;margin:0 0 10px">逃走或沒遇到（{}），建議回去翻講義</h2><div class="dex">{}</div></div>
    <div><h2 style="font-family:var(--display);font-size:20px;margin:0 0 10px">這一輪答錯的題目（{}）</h2><div class="review">{}</div></div>
    <div class="start"><button class="btn" type="button" data-act="again">再打一次</button><button class="btn ghost" type="button" data-act="home">回到首頁</button><a class="btn ghost" href="#records" style="text-decoration:none">看答題紀錄</a></div>
  </div></div>"##,
        esc(&epilogue),
        run.turns,
        run.correct,
        run.perfects,
        run.ults,
        run.best_streak,
        defeated.len(),
        if dex.is_empty() { empty("這次沒有收服任何怪物") } else { dex },
        rest.len(),
        if esc_list.is_empty() { empty("全部收服了") } else { esc_list },
        run.mistakes.len(),
        if mistakes.is_empty() { empty("沒有答錯") } else { mistakes }
    ));
}
