//! 選項池：選項比畫面要顯示的還多時，每次出題抽出 optionCount 個。
//! 單選保證 1 個正解；多選保證至少 2 個正解、至少 1 個錯誤選項。

use super::schema::{Answer, QuestionType, Variant};
use crate::models::random::{below, shuffle};

pub fn instantiate(v: &Variant) -> Variant {
    if !v.pool || v.options.is_none() {
        return v.clone();
    }
    let n = v.option_count.unwrap_or(4) as usize;
    let ans = v.answer.keys();
    let right = shuffle(&v.options().iter().filter(|o| ans.contains(&o.key)).cloned().collect::<Vec<_>>());
    let wrong = shuffle(&v.options().iter().filter(|o| !ans.contains(&o.key)).cloned().collect::<Vec<_>>());
    let mut k = 1;
    if v.kind == QuestionType::Multi {
        let lo = 2.max(n.saturating_sub(wrong.len()));
        let hi = right.len().min(n - 1);
        k = lo + below(hi.saturating_sub(lo) + 1);
    }
    let mut picked: Vec<_> = right.iter().take(k).cloned().collect();
    picked.extend(wrong.iter().take(n - k).cloned());
    let opts = shuffle(&picked);
    let answer = Answer::Keys(ans.iter().filter(|key| opts.iter().any(|o| &o.key == *key)).cloned().collect());
    Variant { options: Some(opts), answer, ..v.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::question_bank::schema::ChoiceOption;

    fn pooled(kind: QuestionType, n: u8, right: &[&str], wrong: &[&str]) -> Variant {
        let opts: Vec<ChoiceOption> =
            right.iter().chain(wrong).map(|k| ChoiceOption { key: k.to_string(), text: format!("t{k}") }).collect();
        Variant {
            id: "v".into(), kind, question: "q".into(), origin: Default::default(), explanation: None, axis: None,
            difficulty: None, passage: None, unverified: false, partial_credit: None, options: Some(opts),
            option_count: Some(n), pool: true, answer: Answer::Keys(right.iter().map(|s| s.to_string()).collect()),
            decoys: None, unordered: false,
        }
    }

    #[test]
    fn single_pool_keeps_exactly_one_answer() {
        let v = pooled(QuestionType::Single, 4, &["A", "B"], &["C", "D", "E", "F"]);
        for _ in 0..50 {
            let x = instantiate(&v);
            assert_eq!(x.options().len(), 4);
            assert_eq!(x.answer.keys().len(), 1);
        }
    }

    #[test]
    fn multi_pool_has_two_right_and_one_wrong() {
        let v = pooled(QuestionType::Multi, 5, &["A", "B", "C", "D"], &["E", "F", "G"]);
        for _ in 0..50 {
            let x = instantiate(&v);
            let k = x.answer.keys().len();
            assert_eq!(x.options().len(), 5);
            assert!(k >= 2 && k <= 4);
        }
    }
}
