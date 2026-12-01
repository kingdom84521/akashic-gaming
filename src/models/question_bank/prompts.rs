//! 請 AI 產題庫用的 prompt。文字本身放在 docs/ 底下（人看的文件和程式用的是同一份）。

use super::validate::Issue;
use crate::APP_NAME;

pub const BANK_FORMAT: &str = include_str!("../../../docs/question-bank-format.md");
const ASK_FIRST: &str = include_str!("../../../docs/prompts/ask-first.md");
const JUDGMENT_AXES: &str = include_str!("../../../docs/prompts/judgment-axes.md");
const FROM_EXISTING: &str = include_str!("../../../docs/prompts/from-existing-questions.md");
const FROM_MATERIAL: &str = include_str!("../../../docs/prompts/from-study-material.md");

fn fill(t: &str) -> String {
    t.replace("{{開始前先問}}", ASK_FIRST.trim_end())
        .replace("{{判別軸}}", JUDGMENT_AXES.trim_end())
        .replace("{{題庫格式}}", BANK_FORMAT.trim_end())
}

/// 已經有題目，請 AI 整理成題庫
pub fn from_existing_questions() -> String {
    fill(FROM_EXISTING)
}

/// 只有課本、講義，請 AI 出題
pub fn from_study_material() -> String {
    fill(FROM_MATERIAL)
}

/// 匯入沒通過時，把錯誤清單包成請 AI 修正的 prompt
pub fn fix_request(errors: &[Issue], parse_error: Option<&str>) -> String {
    let list = match parse_error {
        Some(e) => format!("JSON 解析失敗：{e}"),
        None => errors.iter().enumerate().map(|(i, e)| format!("{}. 位置 {}：{}", i + 1, e.path, e.msg)).collect::<Vec<_>>().join("\n"),
    };
    let count = if parse_error.is_some() { String::new() } else { format!("（共 {} 個）", errors.len()) };
    format!(
        "我把題庫 JSON 匯入「{APP_NAME}」時，沒有通過格式檢查。請依照下面的錯誤清單和規格修正，保留原本的題目內容，只輸出修正後的完整 JSON，不要加任何說明文字，也不要加程式碼區塊標記。\n\n錯誤清單{count}：\n{list}\n\n{}",
        BANK_FORMAT.trim_end()
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn templates_are_fully_filled() {
        for p in [super::from_existing_questions(), super::from_study_material()] {
            assert!(!p.contains("{{"), "還有沒替換的變數");
            assert!(p.contains("schemaVersion"));
        }
    }
}
