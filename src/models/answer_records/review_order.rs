//! 快速複習的出題順序：沒答過的 → 正確率低的 → 很久沒複習的；同一個知識點不連續出。

use super::records::Records;
use crate::models::clock::now_ms;
use crate::models::question_bank::{missing_images, Bank, KnowledgePoint, Variant};
use crate::models::random::random;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewScope {
    /// 全部
    Smart,
    /// 答錯過的
    Wrong,
    /// 沒答過的
    New,
}

pub fn review_pool(bank: &Bank, records: &Records, scope: ReviewScope) -> Vec<(KnowledgePoint, Variant)> {
    let now = now_ms();
    let mut pool: Vec<(f64, &KnowledgePoint, &Variant)> = bank
        .all_variants()
        .filter(|(_, v)| !v.unverified && missing_images(bank, v).is_empty())
        .filter(|(_, v)| {
            let q = records.q.get(&v.id);
            match scope {
                ReviewScope::Smart => true,
                ReviewScope::Wrong => q.is_some_and(|q| q.fail + q.timeout + q.partial > 0),
                ReviewScope::New => q.is_none(),
            }
        })
        .map(|(k, v)| {
            let s = match records.q.get(&v.id) {
                None => -1.0 + random() * 0.1,
                Some(q) => q.correct_rate().unwrap_or(0.0) + ((now - q.last_at) / 8.64e8).min(1.0) * -0.3 + random() * 0.1,
            };
            (s, k, v)
        })
        .collect();
    pool.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(KnowledgePoint, Variant)> = vec![];
    while !pool.is_empty() {
        let i = pool.iter().position(|x| out.last().is_none_or(|(k, _)| k.id != x.1.id)).unwrap_or(0);
        let (_, k, v) = pool.remove(i);
        out.push((k.clone(), v.clone()));
    }
    out
}
