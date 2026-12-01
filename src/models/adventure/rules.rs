//! 冒險的規則參數。改數值只要改這裡，說明見 docs/game-rules.md。

use crate::models::question_bank::QuestionType;

/// 同一隻怪物一局最多出手幾次（之後就逃走）
pub const MAX_APPEAR: u32 = 4;
/// 場上同時最多幾隻怪物
pub const FIELD_SIZE: usize = 3;
pub const PLAYER_HP: i32 = 100;
/// 普通攻擊的傷害
pub const ATTACK: f64 = 10.0;
pub const PERFECT_BONUS: i32 = 5;
pub const CRIT_BONUS: i32 = 5;
/// 在蓄力條前 35% 答對就是「完美破招」
pub const PERFECT_RATIO: f64 = 0.35;
/// 連擊超過這個數字就是暴擊
pub const CRIT_STREAK: u32 = 3;
pub const ENERGY_HIT: u32 = 20;
pub const ENERGY_PERFECT: u32 = 35;
pub const ENERGY_MAX: u32 = 100;
pub const SKILL_COST: u32 = 50;
/// 時停技能停幾秒
pub const FREEZE_SEC: f64 = 6.0;
/// 魔法陣發動的動畫長度
pub const CAST_MS: f64 = 1100.0;
/// 一局在答題中最多躲進死角幾次；題目還沒出現時暫停不算
pub const DODGE_MAX: u32 = 3;
/// 每關大約幾隻怪物
pub const PER_STAGE: usize = 4;

/// 傷害倍率：單選＝普通攻擊；計算 1.5 倍；大招（多選、填充全對）2 倍
pub fn damage_multiplier(t: QuestionType) -> f64 {
    match t {
        QuestionType::Single => 1.0,
        QuestionType::Calc => 1.5,
        QuestionType::Multi | QuestionType::Fill => 2.0,
    }
}

/// 每種題型的基本蓄力時間（秒）
pub fn base_time(t: QuestionType) -> f64 {
    match t {
        QuestionType::Single => 13.0,
        QuestionType::Multi => 22.0,
        QuestionType::Fill => 24.0,
        QuestionType::Calc => 28.0,
    }
}

/// 怪物血量：難度 1→25、3→40、5→60；魔王兩倍（之後還會被題目數量限制，見 Run::new）
pub fn monster_hp(difficulty: f64, boss: bool) -> f64 {
    ((15.0 + difficulty * 9.0) * if boss { 2.0 } else { 1.0 } / 5.0).round() * 5.0
}

/// 怪物攻擊：難度 1→11、5→23；魔王再 +6
pub fn monster_attack(difficulty: f64, boss: bool) -> f64 {
    (8.0 + difficulty * 3.0 + if boss { 6.0 } else { 0.0 }).round()
}

/// 魔王的干擾
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    /// 狂暴詠唱：蓄力變快
    Rage,
    /// 混淆：詠唱途中選項被打亂
    Confuse,
    /// 暗牌：選項先蓋住
    Dark,
}

impl Modifier {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rage => "狂暴詠唱",
            Self::Confuse => "混淆",
            Self::Dark => "暗牌",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Rage => "蓄力速度加快",
            Self::Confuse => "詠唱途中選項會被打亂",
            Self::Dark => "選項暫時蓋住",
        }
    }
}

pub fn type_label(t: QuestionType) -> &'static str {
    match t {
        QuestionType::Single => "單選｜出牌",
        QuestionType::Multi => "多選｜大招",
        QuestionType::Fill => "填充｜大招",
        QuestionType::Calc => "計算｜數字煉成",
    }
}
