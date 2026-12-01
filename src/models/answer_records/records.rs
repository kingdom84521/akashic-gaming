//! 紀錄本身。存到瀏覽器時就是這個結構的 JSON。

use crate::models::clock::{day_key, now_ms};
use crate::models::question_bank::QuestionType;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Full,
    Partial,
    Fail,
    /// 舊紀錄才有；時間到不算作答，載入時會被清掉
    Timeout,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "全對",
            Self::Partial => "部分對",
            Self::Fail => "答錯",
            Self::Timeout => "時間到",
        }
    }
    /// 近期答錯程度：全對 0、部分對 0.5、答錯 1
    pub fn error(self) -> f64 {
        match self {
            Self::Full => 0.0,
            Self::Partial => 0.5,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub t: f64,
    pub r: Outcome,
    #[serde(default)]
    pub ms: f64,
}

/// 一題的累計紀錄
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionRecord {
    pub kp: String,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub n: u32,
    pub full: u32,
    pub partial: u32,
    pub fail: u32,
    #[serde(default)]
    pub timeout: u32,
    #[serde(default)]
    pub perfect: u32,
    /// 最近 10 次
    pub last: Vec<Attempt>,
    pub first: f64,
    #[serde(default)]
    pub last_at: f64,
}

impl QuestionRecord {
    /// 正確率（部分對算一半）
    pub fn correct_rate(&self) -> Option<f64> {
        (self.n > 0).then(|| (self.full as f64 + self.partial as f64 * 0.5) / self.n as f64)
    }
}

/// 一局冒險的紀錄
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    pub at: f64,
    pub mode: String,
    pub result: String,
    pub turns: u32,
    pub correct: u32,
    pub perfects: u32,
    pub ults: u32,
    pub sec: u32,
    pub dex: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunLog {
    pub list: Vec<RunSummary>,
    /// 每天作答幾題（只留最近 120 天）
    pub days: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    /// 題目 id → 紀錄
    pub q: BTreeMap<String, QuestionRecord>,
    pub runs: RunLog,
    /// 已經看過的教學提示
    #[serde(default)]
    pub coached: BTreeMap<String, bool>,
}

impl Records {
    /// 記下一次作答。時間到沒作答的不算，不要呼叫這個
    pub fn record_answer(&mut self, kp: &str, variant_id: &str, kind: QuestionType, outcome: Outcome, perfect: bool, ms: f64) {
        let now = now_ms();
        let q = self.q.entry(variant_id.to_string()).or_insert_with(|| QuestionRecord {
            kp: kp.to_string(), kind, n: 0, full: 0, partial: 0, fail: 0, timeout: 0, perfect: 0, last: vec![], first: now, last_at: now,
        });
        q.n += 1;
        match outcome {
            Outcome::Full => q.full += 1,
            Outcome::Partial => q.partial += 1,
            Outcome::Fail => q.fail += 1,
            Outcome::Timeout => q.timeout += 1,
        }
        if perfect {
            q.perfect += 1;
        }
        q.last.push(Attempt { t: now, r: outcome, ms: ms.round() });
        if q.last.len() > 10 {
            q.last.remove(0);
        }
        q.last_at = now;
        *self.runs.days.entry(day_key(now)).or_insert(0) += 1;
    }

    pub fn record_run(&mut self, run: RunSummary) {
        self.runs.list.push(run);
        if self.runs.list.len() > 60 {
            let extra = self.runs.list.len() - 60;
            self.runs.list.drain(..extra);
        }
        while self.runs.days.len() > 120 {
            let first = self.runs.days.keys().next().cloned().unwrap();
            self.runs.days.remove(&first);
        }
    }

    /// 舊紀錄裡的「時間到」不算作答：從次數和最近紀錄裡扣掉，扣完沒作答過的題目就當作沒答過
    pub fn drop_timeouts(&mut self) {
        self.q.retain(|_, q| {
            if q.timeout == 0 {
                return true;
            }
            q.n = q.n.saturating_sub(q.timeout);
            q.timeout = 0;
            q.last.retain(|a| a.r != Outcome::Timeout);
            if let Some(a) = q.last.last() {
                q.last_at = a.t;
            }
            q.n > 0
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_last_ten_attempts() {
        let mut r = Records::default();
        for _ in 0..12 {
            r.record_answer("K", "V", QuestionType::Single, Outcome::Fail, false, 1000.0);
        }
        assert_eq!(r.q["V"].n, 12);
        assert_eq!(r.q["V"].last.len(), 10);
    }

    #[test]
    fn timeouts_are_removed() {
        let mut r = Records::default();
        r.record_answer("K", "V", QuestionType::Single, Outcome::Timeout, false, 0.0);
        r.drop_timeouts();
        assert!(r.q.is_empty());
    }
}
