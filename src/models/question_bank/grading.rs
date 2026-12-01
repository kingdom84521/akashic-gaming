//! 判定答案對不對。

use super::schema::{QuestionType, Variant};
use unicode_normalization::UnicodeNormalization;

/// 比對用的正規化：全形半形統一（NFKC）、去掉空白和句點、英文轉小寫
pub fn norm(s: &str) -> String {
    s.nfkc()
        .filter(|c| !c.is_whitespace() && *c != '。' && *c != '．')
        .collect::<String>()
        .to_lowercase()
}

/// 看成數字（可以有正負號、小數點、千分位逗號）
pub fn num_val(s: &str) -> Option<f64> {
    let t: String = norm(s).chars().filter(|c| *c != ',').collect();
    let body = t.strip_prefix(['+', '-']).unwrap_or(&t);
    let (int, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    let ok = match frac {
        Some(f) => digits(int) && !f.is_empty() && digits(f),
        None => !int.is_empty() && digits(int),
    };
    if ok { t.parse().ok() } else { None }
}

/// 一個空格的作答是否符合任何一個可接受的答案
pub fn match_blank(input: &str, alts: &[String], numeric: bool) -> bool {
    if numeric {
        if let Some(x) = num_val(input) {
            return alts.iter().any(|a| num_val(a).is_some_and(|y| (x - y).abs() <= 1e-9 * y.abs().max(1.0)));
        }
    }
    let n = norm(input);
    !n.is_empty() && alts.iter().any(|a| norm(a) == n)
}

/// 作答內容：單選、多選是選了哪些選項代號；填充、計算是每個空格填的文字
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    pub chosen: Vec<String>,
    pub blanks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grade {
    /// 1 ＝ 全對，0 ＝ 全錯
    pub ratio: f64,
    /// 填充、計算：每個空格對不對
    pub per_blank: Vec<bool>,
}

/// 多選題答錯的選項會抵銷答對的（避免全選拿分）；計算題要全對才算對
pub fn grade(v: &Variant, r: &Response) -> Grade {
    match v.kind {
        QuestionType::Single => {
            let ok = r.chosen.first().is_some_and(|c| v.answer.keys().first() == Some(c));
            Grade { ratio: if ok { 1.0 } else { 0.0 }, per_blank: vec![] }
        }
        QuestionType::Multi => {
            let ans = v.answer.keys();
            let hits = r.chosen.iter().filter(|k| ans.contains(k)).count();
            let bad = r.chosen.len() - hits;
            let ratio = hits.saturating_sub(bad) as f64 / ans.len().max(1) as f64;
            Grade { ratio, per_blank: vec![] }
        }
        QuestionType::Fill => {
            let ans = v.answer.blanks();
            let per: Vec<bool> = if v.unordered {
                let mut left: Vec<usize> = (0..ans.len()).collect();
                r.blanks
                    .iter()
                    .map(|t| match left.iter().position(|&i| match_blank(t, &ans[i], false)) {
                        Some(j) => {
                            left.remove(j);
                            true
                        }
                        None => false,
                    })
                    .collect()
            } else {
                ans.iter().enumerate().map(|(i, alts)| r.blanks.get(i).is_some_and(|t| match_blank(t, alts, false))).collect()
            };
            let ratio = per.iter().filter(|x| **x).count() as f64 / per.len().max(1) as f64;
            Grade { ratio, per_blank: per }
        }
        QuestionType::Calc => {
            let per: Vec<bool> = v
                .answer
                .blanks()
                .iter()
                .enumerate()
                .map(|(i, alts)| r.blanks.get(i).is_some_and(|t| match_blank(t, alts, true)))
                .collect();
            Grade { ratio: if per.iter().all(|x| *x) { 1.0 } else { 0.0 }, per_blank: per }
        }
    }
}

/// 快速複習、古卷守衛用的判定：不限時，計算題也按空格給部分分
pub fn grade_review(v: &Variant, r: &Response) -> Grade {
    match v.kind {
        QuestionType::Single | QuestionType::Multi => grade(v, r),
        QuestionType::Fill | QuestionType::Calc => {
            let numeric = v.kind == QuestionType::Calc;
            let ans = v.answer.blanks();
            let per: Vec<bool> = if v.unordered {
                let mut left: Vec<usize> = (0..ans.len()).collect();
                r.blanks
                    .iter()
                    .map(|t| match left.iter().position(|&i| match_blank(t, &ans[i], numeric)) {
                        Some(j) => {
                            left.remove(j);
                            true
                        }
                        None => false,
                    })
                    .collect()
            } else {
                ans.iter().enumerate().map(|(i, alts)| r.blanks.get(i).is_some_and(|t| match_blank(t, alts, numeric))).collect()
            };
            let ratio = per.iter().filter(|x| **x).count() as f64 / per.len().max(1) as f64;
            Grade { ratio, per_blank: per }
        }
    }
}

/// 全對、部分對（題目允許時）、答錯
pub fn outcome_of(v: &Variant, ratio: f64) -> crate::models::answer_records::Outcome {
    use crate::models::answer_records::Outcome;
    if ratio >= 1.0 {
        Outcome::Full
    } else if ratio > 0.0 && v.allows_partial() {
        Outcome::Partial
    } else {
        Outcome::Fail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_handles_fullwidth_and_spaces() {
        assert_eq!(norm(" Ｈ２Ｏ 。"), "h2o");
    }

    #[test]
    fn numbers_compare_by_value() {
        assert!(match_blank("86,400", &["86400".into()], true));
        assert!(match_blank("0.3750", &["0.375".into()], true));
        assert!(!match_blank("150", &["15".into()], true));
        assert_eq!(num_val("1.2.3"), None);
        assert_eq!(num_val(".5"), Some(0.5));
    }
}
