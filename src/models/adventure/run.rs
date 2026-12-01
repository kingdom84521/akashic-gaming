//! 一局冒險：怎麼分關、怪物多強、下一招由誰出哪一題、傷害怎麼算、躲進死角的規則。
//! 這裡只有規則和狀態，不碰畫面；動畫和計時由畫面那一層呼叫這裡的函式。

use super::rules::*;
use crate::models::answer_records::difficulty::{knowledge_point_difficulty, variant_difficulty};
use crate::models::answer_records::weights::{balance_scale, pick_weight};
use crate::models::answer_records::{Outcome, Records};
use crate::models::clock::now_ms;
use crate::models::question_bank::grading::{match_blank, norm, num_val};
use crate::models::question_bank::options_pool::instantiate;
use crate::models::question_bank::text_format::plain;
use crate::models::question_bank::{is_battle_variant, Bank, ChoiceOption, KnowledgePoint, Origin, QuestionType, Variant};
use crate::models::random::{pick, random, shuffle, weighted_pick};
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonsterStatus {
    /// 還沒上場
    Queued,
    Field,
    /// 被打倒、收進圖鑑
    Defeated,
    Escaped,
}

#[derive(Clone, Debug)]
pub struct Monster {
    pub id: String,
    pub hp: i32,
    pub max_hp: i32,
    pub boss: bool,
    /// 題庫裡有原題（origin: original）的知識點
    pub elite: bool,
    pub difficulty: f64,
    pub attack: i32,
    /// 這局出手幾次了
    pub appear: u32,
    pub used: Vec<String>,
    pub last_variant: Option<String>,
    pub status: MonsterStatus,
    /// 名字會洩漏答案（例如語言題的單字），打倒前顯示「？？？」
    pub hidden: bool,
}

/// 古卷守衛房間要用的閱讀題：一篇文章＋掛在它上面的題目
#[derive(Clone, Debug)]
pub struct ReadingGroup {
    pub passage_id: String,
    pub kp_id: String,
    pub title: String,
    pub source: String,
    pub variants: Vec<Variant>,
}

/// 答錯的題目（結算畫面列出來複習）
#[derive(Clone, Debug)]
pub struct Mistake {
    pub variant_id: String,
    pub title: String,
    pub question: String,
    pub answer_text: String,
    pub explanation: Option<String>,
    pub source: String,
    pub timeout: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    Clear,
    Defeat,
    BossEscaped,
    Abandon,
}

impl EndReason {
    pub fn key(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Defeat => "defeat",
            Self::BossEscaped => "bossEscaped",
            Self::Abandon => "abandon",
        }
    }
}

/// 魔法陣上的一個咒語（多選的選項、填充的候選詞）
#[derive(Clone, Debug, PartialEq)]
pub struct Spell {
    pub id: String,
    pub text: String,
}

/// 正在進行的一招
#[derive(Clone, Debug)]
pub struct Turn {
    /// 出招的怪物（精靈之泉時是 "__spirit"）
    pub kp_id: String,
    /// 紀錄要算在哪個知識點
    pub record_kp: String,
    pub variant: Variant,
    /// 已被收服的怪物來幫忙出題（答對不扣血）
    pub helper: bool,
    pub spirit: bool,
    pub is_boss: bool,
    pub modifier: Option<Modifier>,
    /// 蓄力總秒數、剩下秒數
    pub total: f64,
    pub left: f64,
    /// 躲進死角後回來的「看過的招」：先蓋牌、不能完美破招、不算連擊
    pub seen: bool,
    pub dodged: bool,
    /// 單選：畫面上的選項順序；被選的；被洞察燒掉的
    pub cards: Vec<ChoiceOption>,
    pub selected: Vec<String>,
    pub burned: Vec<String>,
    /// 計算題：每個空格的輸入
    pub inputs: Vec<String>,
    /// 多選、填充：咒語、已放進魔法陣的、每個空格放了哪個咒語
    pub spells: Vec<Spell>,
    pub chosen: Vec<String>,
    pub slots: Vec<Option<String>>,
}

impl Turn {
    pub fn is_ultimate(&self) -> bool {
        self.variant.kind.is_ultimate()
    }
    /// 已經過了多少比例的蓄力（0～1）
    pub fn charge(&self) -> f64 {
        (1.0 - (self.left / self.total).max(0.0)).clamp(0.0, 1.0)
    }
    /// 目前的作答內容
    pub fn response(&self) -> crate::models::question_bank::grading::Response {
        use crate::models::question_bank::grading::Response;
        match self.variant.kind {
            QuestionType::Single => Response { chosen: self.selected.clone(), blanks: vec![] },
            QuestionType::Multi => Response { chosen: self.chosen.clone(), blanks: vec![] },
            QuestionType::Fill => Response {
                chosen: vec![],
                blanks: self
                    .slots
                    .iter()
                    .map(|s| s.as_ref().and_then(|id| self.spells.iter().find(|x| &x.id == id)).map(|x| x.text.clone()).unwrap_or_default())
                    .collect(),
            },
            QuestionType::Calc => Response { chosen: vec![], blanks: self.inputs.clone() },
        }
    }
    /// 這個咒語是不是正解的一部分
    pub fn spell_is_answer(&self, s: &Spell) -> bool {
        match self.variant.kind {
            QuestionType::Multi => self.variant.answer.keys().contains(&s.id),
            _ => self.variant.answer.blanks().iter().any(|alts| match_blank(&s.text, alts, false)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Run {
    pub kps: Vec<KnowledgePoint>,
    pub monsters: BTreeMap<String, Monster>,
    pub type_filter: Option<QuestionType>,
    pub hp: i32,
    pub max_hp: i32,
    pub attack_mult: f64,
    pub time_bonus: f64,
    pub energy_bonus: u32,
    pub relics: Vec<String>,
    pub streak: u32,
    pub best_streak: u32,
    pub energy: u32,
    pub stages: Vec<Vec<String>>,
    pub stage_idx: usize,
    pub queue: VecDeque<String>,
    pub coins: u32,
    /// 這局已經全對過的題目，不再出
    pub solved: HashSet<String>,
    /// 躲進死角時收回的招：(知識點, 題目)
    pub owed: Vec<(String, String)>,
    pub readings: Vec<ReadingGroup>,
    pub readings_used: Vec<usize>,
    pub boss_id: String,
    pub boss_in: bool,
    pub field: Vec<String>,
    pub last_kp: Option<String>,
    pub dodges_left: u32,
    pub turns: u32,
    pub correct: u32,
    pub perfects: u32,
    pub ults: u32,
    pub mistakes: Vec<Mistake>,
    pub started_at: f64,
    pub end_reason: Option<EndReason>,
}

/// 開始下一招前要先處理的事
#[derive(Clone, Debug)]
pub enum NextStep {
    Defeat,
    StageClear,
    /// 由這隻怪物出這一題
    Begin { kp: String, variant: Variant, helper: bool, seen: bool },
    /// 場上的怪都沒招可出，全部逃走
    AllEscaped { end: Option<EndReason> },
}

fn lcs_len(a: &[char], b: &[char]) -> usize {
    let mut best = 0;
    let mut prev = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        let mut diag = 0;
        for j in 1..=b.len() {
            let tmp = prev[j];
            prev[j] = if a[i - 1] == b[j - 1] { diag + 1 } else { 0 };
            best = best.max(prev[j]);
            diag = tmp;
        }
    }
    best
}

fn is_han(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}
fn is_hiragana(c: char) -> bool {
    ('ぁ'..='ん').contains(&c)
}

/// 知識點名稱就是答案的時候（例如語言題的單字、文法），戰鬥中把怪物名字藏起來，打倒才揭曉
pub fn title_leaks(k: &KnowledgePoint) -> bool {
    let strip_paren = |s: &str| {
        let mut out = String::new();
        let mut depth = 0;
        for c in s.chars() {
            match c {
                '（' | '(' => depth += 1,
                '）' | ')' if depth > 0 => depth -= 1,
                _ if depth == 0 => out.push(c),
                _ => {}
            }
        }
        out
    };
    let t = norm(&strip_paren(plain(&k.title).trim_start_matches(['〜', '~', '～'])));
    if t.is_empty() {
        return false;
    }
    let tc: Vec<char> = t.chars().collect();
    // 動詞、形容詞：比對漢字詞幹（携わる → 携）
    let stem: String = if tc.iter().any(|c| is_han(*c)) && tc.last().is_some_and(|c| is_hiragana(*c)) {
        let end = tc.iter().rposition(|c| !is_hiragana(*c)).map(|i| i + 1).unwrap_or(0);
        if end > 0 && is_han(tc[end - 1]) { tc[..end].iter().collect() } else { t.clone() }
    } else {
        t.clone()
    };
    k.variants.iter().any(|v| {
        let mut xs: Vec<&str> = v.options().iter().map(|o| o.text.as_str()).collect();
        if matches!(v.kind, QuestionType::Fill | QuestionType::Calc) {
            xs.extend(v.answer.blanks().iter().flatten().map(String::as_str));
        }
        xs.extend(v.decoys.iter().flatten().map(String::as_str));
        xs.into_iter().any(|x| {
            let n = norm(plain(x).trim_start_matches(['〜', '~', '～']));
            let nc: Vec<char> = n.chars().collect();
            !n.is_empty() && (n.contains(&t) || (nc.len() >= 2 && t.contains(&n)) || (stem != t && n.contains(&stem)) || lcs_len(&nc, &tc) >= 4)
        })
    })
}

impl Run {
    /// 用題庫開一局。題型篩選（type_filter）為 None 時四種題型都出
    pub fn new(bank: &Bank, records: &Records, type_filter: Option<QuestionType>) -> Option<Run> {
        let kps: Vec<KnowledgePoint> = bank
            .knowledge_points
            .iter()
            .map(|k| KnowledgePoint {
                variants: k.variants.iter().filter(|v| is_battle_variant(bank, v) && type_filter.is_none_or(|t| v.kind == t)).cloned().collect(),
                ..k.clone()
            })
            .filter(|k| !k.variants.is_empty())
            .collect();
        if kps.len() < 2 {
            return None;
        }
        let mut readings: Vec<ReadingGroup> = vec![];
        for k in &bank.knowledge_points {
            for v in &k.variants {
                let Some(pid) = &v.passage else { continue };
                if v.unverified || !bank.passages.contains_key(pid) || !crate::models::question_bank::missing_images(bank, v).is_empty() {
                    continue;
                }
                match readings.iter_mut().find(|g| &g.passage_id == pid && g.kp_id == k.id) {
                    Some(g) => g.variants.push(v.clone()),
                    None => readings.push(ReadingGroup { passage_id: pid.clone(), kp_id: k.id.clone(), title: k.title.clone(), source: k.source.clone(), variants: vec![v.clone()] }),
                }
            }
        }
        let dif: BTreeMap<String, f64> = kps.iter().map(|k| (k.id.clone(), knowledge_point_difficulty(records, k))).collect();
        // 魔王：難度高、題目又夠多的知識點（題目少的血量上限低，當魔王撐不住）
        let boss_score = |k: &KnowledgePoint| dif[&k.id] + 0.5 * k.variants.len().min(4) as f64;
        let boss_id = kps.iter().max_by(|a, b| boss_score(a).total_cmp(&boss_score(b))).unwrap().id.clone();
        let mut monsters = BTreeMap::new();
        for k in &kps {
            let boss = k.id == boss_id;
            let elite = !boss && k.variants.iter().any(|v| v.origin == Origin::Original);
            let ids: Vec<&str> = k.variants.iter().map(|v| v.id.as_str()).collect();
            let sc = balance_scale(records, &ids);
            // 同一局答對過的題目不再出，所以血量不能超過「每題都答對」打得出的傷害：題目越少的怪血越少
            // （以普通攻擊 ×0.8 估，攻擊被詛咒降低時也保證最後一題打得死）
            let cap = 5.0f64.max((k.variants.len() as f64 * ATTACK * 0.8 / 5.0).floor() * 5.0);
            let base = 5.0f64.max(((monster_hp(dif[&k.id], boss) + if elite { 5.0 } else { 0.0 }) * sc.hp / 5.0).round() * 5.0);
            let hp = cap.min(base) as i32;
            monsters.insert(k.id.clone(), Monster {
                id: k.id.clone(), hp, max_hp: hp, boss, elite, difficulty: dif[&k.id],
                attack: 3.0f64.max((monster_attack(dif[&k.id], boss) * sc.atk).round()) as i32,
                appear: 0, used: vec![], last_variant: None, status: MonsterStatus::Queued, hidden: title_leaks(k),
            });
        }
        // 依總知識點數分關：每關約 PER_STAGE 隻，魔王在最後一關
        // 由簡單到難排列（加一點隨機，難度相近的順序每次不同），越後面的關卡越難
        let jit: BTreeMap<&str, f64> = kps.iter().map(|k| (k.id.as_str(), dif[&k.id] + (random() - 0.5) * 0.5)).collect();
        let mut normals: Vec<String> = kps.iter().filter(|k| k.id != boss_id).map(|k| k.id.clone()).collect();
        normals.sort_by(|a, b| jit[a.as_str()].total_cmp(&jit[b.as_str()]));
        let n = 1usize.max((normals.len() as f64 / PER_STAGE as f64).round() as usize);
        let len = normals.len() as f64;
        let stages = (0..n)
            .map(|i| normals[(i as f64 * len / n as f64).round() as usize..((i + 1) as f64 * len / n as f64).round() as usize].to_vec())
            .collect();
        Some(Run {
            kps, monsters, type_filter, hp: PLAYER_HP, max_hp: PLAYER_HP, attack_mult: 1.0, time_bonus: 0.0, energy_bonus: 0,
            relics: vec![], streak: 0, best_streak: 0, energy: 0, stages, stage_idx: 0, queue: VecDeque::new(), coins: 0,
            solved: HashSet::new(), owed: vec![], readings: shuffle(&readings), readings_used: vec![], boss_id, boss_in: false,
            field: vec![], last_kp: None, dodges_left: DODGE_MAX, turns: 0, correct: 0, perfects: 0, ults: 0, mistakes: vec![],
            started_at: now_ms(), end_reason: None,
        })
    }

    pub fn kp(&self, id: &str) -> &KnowledgePoint {
        self.kps.iter().find(|k| k.id == id).expect("knowledge point in run")
    }
    pub fn monster(&self, id: &str) -> &Monster {
        &self.monsters[id]
    }
    pub fn monster_mut(&mut self, id: &str) -> &mut Monster {
        self.monsters.get_mut(id).expect("monster in run")
    }
    pub fn is_final_stage(&self) -> bool {
        self.stage_idx + 1 == self.stages.len()
    }
    /// 怪物顯示的名字（會洩漏答案的，打倒前是「？？？」）
    pub fn monster_name(&self, id: &str, asking: bool) -> String {
        let m = self.monster(id);
        if m.hidden && (asking || m.status != MonsterStatus::Defeated) { "？？？".into() } else { self.kp(id).title.clone() }
    }

    pub fn start_stage(&mut self, i: usize) {
        self.stage_idx = i;
        self.queue = self.stages[i].iter().cloned().collect();
        self.field.clear();
    }

    pub fn stage_done(&self) -> bool {
        self.queue.is_empty() && !self.field.iter().any(|id| self.monster(id).status == MonsterStatus::Field)
    }

    /// 補怪物上場。回傳 (新上場的, 魔王是否這次登場)
    pub fn refill(&mut self) -> (Vec<String>, bool) {
        let alive: Vec<String> = self.field.iter().filter(|id| self.monster(id).status == MonsterStatus::Field).cloned().collect();
        self.field = alive;
        let mut added = vec![];
        while self.field.len() < FIELD_SIZE {
            let Some(id) = self.queue.pop_front() else { break };
            self.monster_mut(&id).status = MonsterStatus::Field;
            self.field.push(id.clone());
            added.push(id);
        }
        if self.is_final_stage() && !self.boss_in && self.queue.is_empty() && self.field.len() <= 1 {
            self.boss_in = true;
            let b = self.boss_id.clone();
            self.monster_mut(&b).status = MonsterStatus::Field;
            self.field.push(b.clone());
            added.push(b);
            return (added, true);
        }
        (added, false)
    }

    pub fn fresh_variants(&self, kp: &str) -> Vec<&Variant> {
        self.kp(kp).variants.iter().filter(|v| !self.solved.contains(&v.id)).collect()
    }
    pub fn has_fresh(&self, kp: &str) -> bool {
        !self.fresh_variants(kp).is_empty()
    }

    /// 依答題紀錄加權：答錯過的比較常出，一直答對的比較少出；這一局還沒出過的招再 ×1.5，剛出過的那招不連續出
    pub fn pick_variant(&self, records: &Records, kp: &str) -> Variant {
        let m = self.monster(kp);
        let fresh = self.fresh_variants(kp);
        let pool: Vec<&Variant> = if fresh.len() > 1 { fresh.into_iter().filter(|v| Some(&v.id) != m.last_variant.as_ref()).collect() } else { fresh };
        (*weighted_pick(&pool, |v| pick_weight(records, &v.id) * if m.used.contains(&v.id) { 1.0 } else { 1.5 }).unwrap()).clone()
    }

    /// 開始下一招前：檢查輸贏、退場、決定由誰出哪一題。會修改怪物狀態（逃走）
    pub fn next_step(&mut self, records: &Records) -> (NextStep, Vec<String>) {
        if self.hp <= 0 {
            return (NextStep::Defeat, vec![]);
        }
        if !self.is_final_stage() && self.stage_done() {
            return (NextStep::StageClear, vec![]);
        }
        // 保險：題目出完還沒倒（攻擊被壓得很低時才可能）就退場，不算收服
        let mut escaped = vec![];
        for id in self.field.clone() {
            if self.monster(&id).status == MonsterStatus::Field && !self.has_fresh(&id) {
                self.monster_mut(&id).status = MonsterStatus::Escaped;
                escaped.push(id);
            }
        }
        if !self.is_final_stage() && self.stage_done() {
            return (NextStep::StageClear, escaped);
        }
        // 躲進死角時收回的招優先還回來（不接在換招的下一手，也不受出場次數限制）
        let owed: Vec<(String, String)> = self
            .owed
            .iter()
            .filter(|(k, v)| !self.solved.contains(v) && matches!(self.monster(k).status, MonsterStatus::Field | MonsterStatus::Defeated))
            .cloned()
            .collect();
        self.owed = owed;
        if let Some(pos) = self.owed.iter().position(|(k, _)| Some(k) != self.last_kp.as_ref()) {
            let (k, vid) = self.owed.remove(pos);
            let variant = self.kp(&k).variants.iter().find(|x| x.id == vid).unwrap().clone();
            let helper = self.monster(&k).status == MonsterStatus::Defeated;
            return (NextStep::Begin { kp: k, variant, helper, seen: true }, escaped);
        }
        let ok = |r: &Run, id: &String, status: MonsterStatus| {
            let m = r.monster(id);
            m.status == status && m.appear < MAX_APPEAR && r.has_fresh(id) && Some(id) != r.last_kp.as_ref()
        };
        let mut cands: Vec<String> = self.field.iter().filter(|id| ok(self, id, MonsterStatus::Field)).cloned().collect();
        let mut helper = false;
        if cands.is_empty() && self.field.iter().any(|id| self.monster(id).status == MonsterStatus::Field) {
            let helpers: Vec<String> = self.monsters.keys().filter(|id| ok(self, id, MonsterStatus::Defeated)).cloned().collect();
            if let Some(h) = pick(&helpers) {
                cands = vec![h.clone()];
                helper = true;
            }
        }
        if cands.is_empty() {
            for id in self.field.clone() {
                if self.monster(&id).status == MonsterStatus::Field {
                    escaped.push(id.clone());
                }
                self.monster_mut(&id).status = MonsterStatus::Escaped;
            }
            self.field.clear();
            let end = self.boss_in.then(|| {
                if self.monster(&self.boss_id).status == MonsterStatus::Defeated { EndReason::Clear } else { EndReason::BossEscaped }
            });
            return (NextStep::AllEscaped { end }, escaped);
        }
        // 怪物出招也照題目權重：身上有答錯過的題目的怪，比較常出招
        let kp = if cands.contains(&self.boss_id) && random() < 0.6 {
            self.boss_id.clone()
        } else {
            weighted_pick(&cands, |id| self.fresh_variants(id).iter().map(|v| pick_weight(records, &v.id)).fold(0.0, f64::max)).unwrap().clone()
        };
        let variant = self.pick_variant(records, &kp);
        (NextStep::Begin { kp, variant, helper, seen: false }, escaped)
    }

    /// 填充題的咒語：正解＋干擾項。沒有 decoys 時，從其他填充／計算題的答案挑同類型（數字對數字、文字對文字）
    pub fn fill_spells(&self, v: &Variant) -> Vec<Spell> {
        let answers: Vec<String> = v.answer.blanks().iter().map(|a| a.first().cloned().unwrap_or_default()).collect();
        let mut decoys = v.decoys.clone().unwrap_or_default();
        if decoys.is_empty() {
            let is_num = |s: &str| num_val(s).is_some();
            let want_num = answers.iter().any(|a| is_num(a));
            let mut pool: Vec<String> = vec![];
            for x in self.kps.iter().flat_map(|k| &k.variants) {
                if x.id == v.id || !matches!(x.kind, QuestionType::Fill | QuestionType::Calc) {
                    continue;
                }
                for a in x.answer.blanks() {
                    let t = a.first().cloned().unwrap_or_default();
                    if !pool.contains(&t) && is_num(&t) == want_num && !v.answer.blanks().iter().any(|alts| alts.iter().any(|y| norm(y) == norm(&t))) {
                        pool.push(t);
                    }
                }
            }
            decoys = shuffle(&pool);
        }
        let need = 3.max(5.min(answers.len() + 2));
        let mut all = answers;
        all.extend(decoys.into_iter().take(need));
        shuffle(&all).into_iter().enumerate().map(|(i, text)| Spell { id: format!("s{i}"), text }).collect()
    }

    /// 開始一招：抽選項、算蓄力時間、決定魔王干擾
    pub fn begin_turn(&mut self, records: &Records, kp: &str, v: &Variant, helper: bool, spirit: bool, seen: bool) -> Turn {
        let v = instantiate(v);
        let time_bonus = self.time_bonus;
        self.turns += 1;
        self.last_kp = Some(kp.to_string());
        let is_boss = kp == self.boss_id && !spirit;
        let m = self.monster_mut(kp);
        m.appear += 1;
        m.used.push(v.id.clone());
        m.last_variant = Some(v.id.clone());
        let modifier = if is_boss && m.appear > 1 {
            Some(if v.kind == QuestionType::Calc { Modifier::Rage } else { *pick(&[Modifier::Rage, Modifier::Confuse, Modifier::Dark]).unwrap() })
        } else {
            None
        };
        let text_len = v.question.chars().count() + v.options().iter().map(|o| o.text.chars().count()).sum::<usize>();
        let mut total = base_time(v.kind)
            + (0.0f64.max(text_len as f64 - 40.0) * 0.08).min(8.0)
            + (variant_difficulty(records, &v) - 1.0) * 1.5
            + time_bonus
            + if spirit { 6.0 } else { 0.0 };
        if modifier == Some(Modifier::Rage) {
            total *= 0.65;
        }
        let spells = match v.kind {
            QuestionType::Multi => shuffle(v.options()).into_iter().map(|o| Spell { id: o.key, text: o.text }).collect(),
            QuestionType::Fill => self.fill_spells(&v),
            _ => vec![],
        };
        Turn {
            kp_id: if spirit { "__spirit".into() } else { kp.to_string() },
            record_kp: kp.to_string(),
            helper,
            spirit,
            is_boss,
            modifier,
            total,
            left: total,
            seen,
            dodged: false,
            cards: if v.kind == QuestionType::Single { shuffle(v.options()) } else { vec![] },
            selected: vec![],
            burned: vec![],
            inputs: if v.kind == QuestionType::Calc { vec![String::new(); v.answer.len()] } else { vec![] },
            spells,
            chosen: vec![],
            slots: if v.kind == QuestionType::Fill { vec![None; v.answer.len()] } else { vec![] },
            variant: v,
        }
    }

    /// 傷害：普通攻擊 × 題型倍率 × 攻擊加成，全對時再加完美破招、暴擊
    pub fn damage(&self, t: QuestionType, perfect: bool, seen: bool) -> i32 {
        let mut d = (ATTACK * damage_multiplier(t) * self.attack_mult).round() as i32;
        if perfect {
            d += PERFECT_BONUS;
        }
        if self.streak > CRIT_STREAK && !seen {
            d += CRIT_BONUS;
        }
        d
    }

    pub fn is_crit(&self, perfect: bool, seen: bool) -> bool {
        perfect || (self.streak > CRIT_STREAK && !seen)
    }

    /// 答對：連擊（看過的招不算）、集氣
    pub fn on_correct(&mut self, perfect: bool, seen: bool) {
        if !seen {
            self.streak += 1;
        }
        self.best_streak = self.best_streak.max(self.streak);
        self.correct += 1;
        if perfect {
            self.perfects += 1;
        }
        self.energy = ENERGY_MAX.min(self.energy + if perfect { ENERGY_PERFECT } else { ENERGY_HIT } + self.energy_bonus);
    }

    /// 對怪物造成傷害。回傳這隻怪是不是倒了
    pub fn hit_monster(&mut self, kp: &str, dmg: i32) -> bool {
        let m = self.monster_mut(kp);
        m.hp = (m.hp - dmg).max(0);
        if m.hp == 0 {
            m.status = MonsterStatus::Defeated;
            true
        } else {
            false
        }
    }

    /// 出手次數用完還沒倒的怪物逃走
    pub fn check_escape(&mut self, kp: &str) -> bool {
        let m = self.monster_mut(kp);
        if m.status == MonsterStatus::Field && m.appear >= MAX_APPEAR {
            m.status = MonsterStatus::Escaped;
            return true;
        }
        false
    }

    /// 打倒怪物拿到的金幣
    pub fn reward(&mut self, kp: &str) -> u32 {
        let m = self.monster(kp);
        let gain = if m.boss { 40 } else if m.elite { 15 } else { 10 };
        self.coins += gain;
        gain
    }

    /// 一招結束：記錄作答、全對的題目這局不再出、答錯的列進複習清單
    pub fn finish_turn(&mut self, records: &mut Records, t: &Turn, outcome: Option<Outcome>, perfect: bool) {
        let v = &t.variant;
        if outcome == Some(Outcome::Full) {
            self.solved.insert(v.id.clone());
        }
        if let Some(o) = outcome {
            records.record_answer(&t.record_kp, &v.id, v.kind, o, perfect, (t.total - t.left.max(0.0)) * 1000.0);
        }
        if outcome != Some(Outcome::Full) {
            let k = self.kp(&t.record_kp);
            self.mistakes.push(Mistake {
                variant_id: v.id.clone(), title: k.title.clone(), question: v.question.clone(), answer_text: v.answer_text(),
                explanation: v.explanation.clone(), source: k.source.clone(), timeout: outcome.is_none(),
            });
        }
    }

    // ===== 躲進死角（答題中暫停） =====

    /// 答題中能不能躲。回傳 Err(說明) 表示不行
    pub fn can_dodge(&self, t: &Turn) -> Result<(), &'static str> {
        if t.dodged {
            return Err("這一招已經躲過一次，躲不掉了");
        }
        if self.dodges_left == 0 {
            return Err("已經沒有死角可以躲了");
        }
        if self.find_swap(t).is_none() {
            return Err("敵人只剩這一招，躲不掉了");
        }
        Ok(())
    }

    /// 躲開後換誰出招：先找同一隻怪物的其他題，沒有就換場上別隻怪物
    pub fn find_swap(&self, t: &Turn) -> Option<(String, bool)> {
        if t.spirit {
            return None;
        }
        if self.fresh_variants(&t.record_kp).iter().any(|v| v.id != t.variant.id) {
            return Some((t.record_kp.clone(), t.helper));
        }
        self.field
            .iter()
            .find(|id| **id != t.record_kp && self.monster(id).status == MonsterStatus::Field && self.has_fresh(id))
            .map(|id| (id.clone(), false))
    }

    pub fn use_dodge(&mut self, t: &mut Turn) {
        self.dodges_left -= 1;
        t.dodged = true;
    }

    /// 從死角回來：剛才那招收起來（之後一定再出），換一招。回傳 (新的一招, 是不是同一隻怪物)
    pub fn swap_after_dodge(&mut self, records: &Records, t: &Turn) -> Option<(Turn, bool)> {
        let (kp, helper) = self.find_swap(t)?;
        let m = self.monster_mut(&t.record_kp);
        m.appear = m.appear.saturating_sub(1);
        m.used.pop();
        self.turns = self.turns.saturating_sub(1);
        if !self.owed.iter().any(|(_, v)| v == &t.variant.id) {
            self.owed.push((t.record_kp.clone(), t.variant.id.clone()));
        }
        let pool: Vec<Variant> = self.fresh_variants(&kp).into_iter().filter(|x| x.id != t.variant.id).cloned().collect();
        let v = weighted_pick(&pool, |v| pick_weight(records, &v.id))?.clone();
        let same = kp == t.record_kp;
        Some((self.begin_turn(records, &kp, &v, helper, false, false), same))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::question_bank::validate::validate;

    fn bank(text: &str) -> Bank {
        validate(&serde_json::from_str(text).unwrap()).bank.unwrap()
    }

    #[test]
    fn monster_hp_never_exceeds_what_its_questions_can_deal() {
        for text in [
            include_str!("../../../public/sample-banks/common-knowledge.json"),
            include_str!("../../../public/sample-banks/jlpt-n5.json"),
        ] {
            let b = bank(text);
            let run = Run::new(&b, &Records::default(), None).unwrap();
            for m in run.monsters.values() {
                let n = run.kp(&m.id).variants.len() as f64;
                assert!(m.max_hp as f64 <= (n * ATTACK * 0.8).max(5.0), "{} hp {} with {} questions", m.id, m.max_hp, n);
            }
        }
    }

    #[test]
    fn boss_is_in_no_stage_and_every_monster_appears_once() {
        let b = bank(include_str!("../../../public/sample-banks/jlpt-n5.json"));
        let run = Run::new(&b, &Records::default(), None).unwrap();
        let all: Vec<&String> = run.stages.iter().flatten().collect();
        assert!(!all.contains(&&run.boss_id));
        assert_eq!(all.len() + 1, run.monsters.len());
    }

    #[test]
    fn dodge_swaps_and_owes_the_question() {
        let b = bank(include_str!("../../../public/sample-banks/common-knowledge.json"));
        let records = Records::default();
        let mut run = Run::new(&b, &records, None).unwrap();
        run.start_stage(0);
        run.refill();
        let (step, _) = run.next_step(&records);
        let NextStep::Begin { kp, variant, helper, seen } = step else { panic!() };
        let mut t = run.begin_turn(&records, &kp, &variant, helper, false, seen);
        assert!(run.can_dodge(&t).is_ok());
        run.use_dodge(&mut t);
        assert_eq!(run.can_dodge(&t), Err("這一招已經躲過一次，躲不掉了"));
        let (next, _) = run.swap_after_dodge(&records, &t).unwrap();
        assert_ne!(next.variant.id, t.variant.id);
        assert_eq!(run.owed, vec![(t.record_kp.clone(), t.variant.id.clone())]);
        assert_eq!(run.dodges_left, DODGE_MAX - 1);
    }

    #[test]
    fn hidden_names_for_vocabulary() {
        let b = bank(include_str!("../../../public/sample-banks/jlpt-n5.json"));
        assert!(b.knowledge_points.iter().filter(|k| title_leaks(k)).count() > 10);
    }
}
