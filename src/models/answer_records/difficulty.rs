//! 難度：題庫填的 difficulty（1～5）優先，沒填就自動估；答過 3 次以上會依個人正確率調整。

use super::records::Records;
use crate::models::question_bank::{text_format::plain, KnowledgePoint, QuestionType, Variant};

pub fn auto_difficulty(v: &Variant) -> f64 {
    let mut d = match v.kind {
        QuestionType::Single => 1.5,
        QuestionType::Multi => 2.6,
        QuestionType::Fill => 2.3,
        QuestionType::Calc => 3.0,
    };
    if v.options.is_some() {
        d += (v.option_count.map(f64::from).unwrap_or(v.options().len() as f64) - 4.0) * 0.25;
    }
    if v.kind == QuestionType::Multi {
        d += (v.answer.len() as f64 - 2.0) * 0.2;
    }
    if matches!(v.kind, QuestionType::Fill | QuestionType::Calc) {
        d += (v.answer.len() as f64 - 1.0) * 0.4;
    }
    d += ((plain(&v.question).chars().count() as f64 - 30.0) / 60.0).clamp(0.0, 1.0);
    d.clamp(1.0, 5.0)
}

pub fn variant_difficulty(records: &Records, v: &Variant) -> f64 {
    let base = v.difficulty.map(f64::from).unwrap_or_else(|| auto_difficulty(v));
    match records.q.get(&v.id) {
        Some(q) if q.n >= 3 => (base * 0.6 + (1.0 + (1.0 - q.correct_rate().unwrap_or(0.0)) * 4.0) * 0.4).clamp(1.0, 5.0),
        _ => base,
    }
}

pub fn knowledge_point_difficulty(records: &Records, k: &KnowledgePoint) -> f64 {
    if k.variants.is_empty() {
        return 1.0;
    }
    k.variants.iter().map(|v| variant_difficulty(records, v)).sum::<f64>() / k.variants.len() as f64
}

/// ★★★☆☆
pub fn stars(d: f64) -> String {
    let n = d.round().clamp(0.0, 5.0) as usize;
    format!("{}{}", "★".repeat(n), "☆".repeat(5 - n))
}
