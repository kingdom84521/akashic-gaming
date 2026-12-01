//! 題庫：格式、匯入檢查、文字標記、選項池、判定答案，以及請 AI 產題庫用的 prompt。

pub mod grading;
pub mod options_pool;
pub mod prompts;
pub mod schema;
pub mod text_format;
pub mod validate;

pub use schema::*;

/// 這題能不能在戰鬥中出：沒標「待確認」、不是閱讀題、圖片都有
pub fn is_battle_variant(bank: &Bank, v: &Variant) -> bool {
    !v.unverified && v.passage.is_none() && missing_images(bank, v).is_empty()
}

/// 題目裡引用了、但題庫裡還沒有的圖片
pub fn missing_images(bank: &Bank, v: &Variant) -> Vec<String> {
    v.strings()
        .into_iter()
        .flat_map(text_format::image_refs)
        .filter(|r| image_src(bank, r).is_none())
        .collect()
}

/// 圖片引用 → 可以放進 <img src> 的 data URI
pub fn image_src<'a>(bank: &'a Bank, r: &'a str) -> Option<&'a str> {
    match r.strip_prefix("img:") {
        Some(id) => bank.images.get(id).map(String::as_str).filter(|d| text_format::is_data_image(d)),
        None => text_format::is_data_image(r).then_some(r),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BankStats {
    pub knowledge_points: usize,
    pub battle_knowledge_points: usize,
    pub total: usize,
    pub single: usize,
    pub multi: usize,
    pub fill: usize,
    pub calc: usize,
    pub unverified: usize,
    pub missing_image: usize,
    pub reading: usize,
    pub passages: usize,
}

pub fn stats(b: &Bank) -> BankStats {
    let vs: Vec<&Variant> = b.knowledge_points.iter().flat_map(|k| &k.variants).collect();
    let by = |t: QuestionType| vs.iter().filter(|v| v.kind == t && !v.unverified && v.passage.is_none()).count();
    let reading: Vec<&&Variant> = vs.iter().filter(|v| v.passage.is_some() && !v.unverified && missing_images(b, v).is_empty()).collect();
    let mut ps: Vec<&String> = reading.iter().filter_map(|v| v.passage.as_ref()).collect();
    ps.sort();
    ps.dedup();
    BankStats {
        knowledge_points: b.knowledge_points.len(),
        battle_knowledge_points: b.knowledge_points.iter().filter(|k| k.variants.iter().any(|v| v.passage.is_none())).count(),
        total: vs.len(),
        single: by(QuestionType::Single),
        multi: by(QuestionType::Multi),
        fill: by(QuestionType::Fill),
        calc: by(QuestionType::Calc),
        unverified: vs.iter().filter(|v| v.unverified).count(),
        missing_image: vs.iter().filter(|v| !v.unverified && !missing_images(b, v).is_empty()).count(),
        reading: reading.len(),
        passages: ps.len(),
    }
}
