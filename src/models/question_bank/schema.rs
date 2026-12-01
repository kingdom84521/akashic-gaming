//! 題庫的資料格式。欄位名稱和 JSON 一樣（camelCase），詳細說明見 docs/question-bank-format.md。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bank {
    pub schema_version: u32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_count: Option<OptionCount>,
    pub knowledge_points: Vec<KnowledgePoint>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub passages: BTreeMap<String, Passage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<Relation>,
}

/// 單選、多選題每題顯示幾個選項
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OptionCount {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub single: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub title: String,
    pub source: String,
    pub text: String,
}

/// 兩個知識點之間的關係。weight 是正數、沒有上限，只拿來互相比較
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub a: String,
    pub b: String,
    pub weight: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KnowledgePoint {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub source: String,
    pub variants: Vec<Variant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionType {
    Single,
    Multi,
    Fill,
    Calc,
}

impl QuestionType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Single => "單選",
            Self::Multi => "多選",
            Self::Fill => "填充",
            Self::Calc => "計算",
        }
    }
    /// 多選、填充是「大招」（魔法陣）
    pub fn is_ultimate(self) -> bool {
        matches!(self, Self::Multi | Self::Fill)
    }
    pub fn has_options(self) -> bool {
        matches!(self, Self::Single | Self::Multi)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Original,
    #[default]
    Generated,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub key: String,
    pub text: String,
}

/// 單選、多選：正解的選項代號；填充、計算：每個空格一組可接受的答案
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Keys(Vec<String>),
    Blanks(Vec<Vec<String>>),
}

impl Answer {
    pub fn keys(&self) -> &[String] {
        match self {
            Self::Keys(k) => k,
            Self::Blanks(_) => &[],
        }
    }
    pub fn blanks(&self) -> &[Vec<String>] {
        match self {
            Self::Blanks(b) => b,
            Self::Keys(_) => &[],
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Self::Keys(k) => k.len(),
            Self::Blanks(b) => b.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// 一個知識點的一種問法（遊戲裡的一招）
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub question: String,
    #[serde(default)]
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passage: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub unverified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_credit: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<ChoiceOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_count: Option<u8>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pool: bool,
    pub answer: Answer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoys: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub unordered: bool,
}

impl Variant {
    pub fn options(&self) -> &[ChoiceOption] {
        self.options.as_deref().unwrap_or(&[])
    }
    pub fn option_text(&self, key: &str) -> &str {
        self.options().iter().find(|o| o.key == key).map(|o| o.text.as_str()).unwrap_or("")
    }
    pub fn allows_partial(&self) -> bool {
        self.partial_credit.unwrap_or(false)
    }
    /// 所有會顯示在畫面上的文字（用來找圖片引用）
    pub fn strings(&self) -> Vec<&str> {
        let mut out = vec![self.question.as_str()];
        if let Some(e) = &self.explanation {
            out.push(e);
        }
        out.extend(self.options().iter().map(|o| o.text.as_str()));
        out.extend(self.answer.blanks().iter().flatten().map(|s| s.as_str()));
        out.extend(self.decoys.iter().flatten().map(|s| s.as_str()));
        out
    }
    /// 正解的文字（給解析、答題紀錄顯示）
    pub fn answer_text(&self) -> String {
        match &self.answer {
            Answer::Keys(keys) => keys.iter().map(|k| self.option_text(k).to_string()).collect::<Vec<_>>().join("、"),
            Answer::Blanks(b) => b.iter().map(|alts| alts.first().cloned().unwrap_or_default()).collect::<Vec<_>>().join("、"),
        }
    }
}

impl Bank {
    pub fn knowledge_point(&self, id: &str) -> Option<&KnowledgePoint> {
        self.knowledge_points.iter().find(|k| k.id == id)
    }
    pub fn passage_of(&self, v: &Variant) -> Option<&Passage> {
        v.passage.as_ref().and_then(|p| self.passages.get(p))
    }
    pub fn all_variants(&self) -> impl Iterator<Item = (&KnowledgePoint, &Variant)> {
        self.knowledge_points.iter().flat_map(|k| k.variants.iter().map(move |v| (k, v)))
    }
}
