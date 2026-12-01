//! 依作答紀錄調整出題率。
//!
//! 每題的「近期答錯程度」e：最近 10 次作答，越近的權重越大（每往前一次 ×0.6）；全對 0、部分對 0.5、答錯 1。
//! 出題權重：沒答過 1；答過的 0.3＋2.2×e（一直答對 → 0.3，最近都答錯 → 2.5）。

use super::records::{QuestionRecord, Records};

pub fn recent_error(q: Option<&QuestionRecord>) -> Option<f64> {
    let q = q?;
    if q.last.is_empty() {
        return None;
    }
    let n = q.last.len();
    let (mut s, mut ws) = (0.0, 0.0);
    for (i, a) in q.last.iter().enumerate() {
        let w = 0.6f64.powi((n - 1 - i) as i32);
        s += w * a.r.error();
        ws += w;
    }
    Some(s / ws)
}

pub fn pick_weight(records: &Records, variant_id: &str) -> f64 {
    match recent_error(records.q.get(variant_id)) {
        None => 1.0,
        Some(e) => 0.3 + 2.2 * e,
    }
}

/// 怪物血量、攻擊的修正倍率
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalanceScale {
    pub hp: f64,
    pub atk: f64,
}

/// 出題率改變後，同一隻怪「平均要幾回合才打得倒」和「平均會打中你幾次」也會變。
/// 跟「不調整出題率」比較，用怪物的血量和攻擊把它拉回原本的水準：
/// 回合數 ∝ 血量 ÷ 答對率 → 血量 ×（加權答對率 ÷ 平均答對率）；
/// 受到的傷害 ∝ 回合數 × 答錯率 × 攻擊 → 攻擊 ×（平均答錯率 ÷ 加權答錯率）
pub fn balance_scale(records: &Records, variant_ids: &[&str]) -> BalanceScale {
    let known: Vec<f64> = records.q.values().filter_map(|q| recent_error(Some(q))).collect();
    let p0 = if known.is_empty() { 0.6 } else { 1.0 - known.iter().sum::<f64>() / known.len() as f64 };
    let ps: Vec<f64> = variant_ids.iter().map(|id| recent_error(records.q.get(*id)).map(|e| 1.0 - e).unwrap_or(p0)).collect();
    let ws: Vec<f64> = variant_ids.iter().map(|id| pick_weight(records, id)).collect();
    if ps.is_empty() {
        return BalanceScale { hp: 1.0, atk: 1.0 };
    }
    let pu = ps.iter().sum::<f64>() / ps.len() as f64;
    let pw = ps.iter().zip(&ws).map(|(p, w)| p * w).sum::<f64>() / ws.iter().sum::<f64>();
    BalanceScale {
        hp: (pw.max(0.05) / pu.max(0.05)).clamp(0.5, 1.5),
        atk: ((1.0 - pu).max(0.05) / (1.0 - pw).max(0.05)).clamp(0.5, 1.5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::answer_records::Outcome;
    use crate::models::question_bank::QuestionType;

    #[test]
    fn wrong_answers_raise_the_weight() {
        let mut r = Records::default();
        assert_eq!(pick_weight(&r, "V"), 1.0);
        r.record_answer("K", "V", QuestionType::Single, Outcome::Fail, false, 0.0);
        assert!((pick_weight(&r, "V") - 2.5).abs() < 1e-9);
        r.record_answer("K", "W", QuestionType::Single, Outcome::Full, false, 0.0);
        assert!((pick_weight(&r, "W") - 0.3).abs() < 1e-9);
    }
}
