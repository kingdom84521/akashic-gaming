//! 關卡之間的事件：兩扇門裡的精靈之泉、遺物寶箱、許願井、流浪書商、巫婆的藥，以及古卷守衛（閱讀題）。
//! 事件紀錄的文字用題庫的文字標記（**粗體**），畫面直接用同一套方式顯示。

use super::rules::{ENERGY_MAX, MAX_APPEAR};
use super::run::{Mistake, Run};
use crate::models::answer_records::Records;
use crate::models::question_bank::grading::num_val;
use crate::models::question_bank::{KnowledgePoint, QuestionType, Variant};
use crate::models::random::{below, pick, random, shuffle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Spring,
    Chest,
    Well,
    Shop,
    Witch,
    Guard,
}

impl EventKind {
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Spring => "泉",
            Self::Chest => "寶",
            Self::Well => "井",
            Self::Shop => "商",
            Self::Witch => "巫",
            Self::Guard => "卷",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Spring => "精靈之泉",
            Self::Chest => "遺物寶箱",
            Self::Well => "許願井",
            Self::Shop => "流浪書商",
            Self::Witch => "巫婆的藥",
            Self::Guard => "古卷守衛",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Spring => "泉之精靈會出一題你最不熟的題目。答對：攻擊 +20% 並回滿生命；答錯：回復 15 點生命。",
            Self::Chest => "三件遺物任選一件，效果持續到這次冒險結束。",
            Self::Well => "投 20 枚金幣許一次願：可能撈到知識卷軸、遺物，或回復生命。可以一直許到沒錢。",
            Self::Shop => "用打怪賺的金幣買點東西。全部都是對你有利的道具。",
            Self::Witch => "三瓶藥各寫著一句話，只能喝一瓶。喝到寫著正確敘述的藥有好處，喝到錯的會倒楣。",
            Self::Guard => "一位不攻擊人的守衛，守著一卷古文和幾道封印。沒有時間限制，文章隨時可以翻回去看。解開封印就有獎賞。",
        }
    }
}

/// 兩扇門：從五種事件抽兩個；還有沒讀過的閱讀題時，六成機率其中一扇換成古卷守衛
pub fn doors(run: &Run) -> [EventKind; 2] {
    let all = shuffle(&[EventKind::Spring, EventKind::Chest, EventKind::Well, EventKind::Shop, EventKind::Witch]);
    let mut d = [all[0], all[1]];
    if next_reading(run).is_some() && random() < 0.6 {
        d[below(2)] = EventKind::Guard;
    }
    d
}

pub fn next_reading(run: &Run) -> Option<usize> {
    (0..run.readings.len()).find(|i| !run.readings_used.contains(i))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relic {
    Quill,
    Hourglass,
    Ink,
    Bookmark,
    Lamp,
}

pub const RELICS: [Relic; 5] = [Relic::Quill, Relic::Hourglass, Relic::Ink, Relic::Bookmark, Relic::Lamp];

impl Relic {
    pub fn name(self) -> &'static str {
        match self {
            Self::Quill => "鋒利羽筆",
            Self::Hourglass => "沙漏碎片",
            Self::Ink => "無盡墨水瓶",
            Self::Bookmark => "守護書籤",
            Self::Lamp => "長明燈",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Quill => "攻擊力 +20%",
            Self::Hourglass => "每招蓄力時間 +3 秒",
            Self::Ink => "每次答對多得 15 點氣",
            Self::Bookmark => "最大生命 +20，並回復 20 點",
            Self::Lamp => "回復 30 點生命",
        }
    }
    /// 套用效果。長明燈是一次性的回復，不列進身上的遺物
    pub fn apply(self, run: &mut Run) {
        match self {
            Self::Quill => run.attack_mult *= 1.2,
            Self::Hourglass => run.time_bonus += 3.0,
            Self::Ink => run.energy_bonus += 15,
            Self::Bookmark => {
                run.max_hp += 20;
                run.hp = run.max_hp.min(run.hp + 20);
            }
            Self::Lamp => run.hp = run.max_hp.min(run.hp + 30),
        }
        if self != Self::Lamp {
            run.relics.push(self.name().into());
        }
    }
}

pub fn chest_offer() -> Vec<Relic> {
    shuffle(&RELICS).into_iter().take(3).collect()
}

// ===== 流浪書商 =====

#[derive(Clone, Debug)]
pub struct ShopItem {
    pub name: &'static str,
    pub description: &'static str,
    pub price: u32,
    /// 可以重複購買
    pub repeat: bool,
    pub sold: bool,
    relic: Option<Relic>,
}

pub fn shop_stock() -> Vec<ShopItem> {
    let item = |r: Relic, price| ShopItem { name: r.name(), description: r.description(), price, repeat: false, sold: false, relic: Some(r) };
    vec![
        ShopItem { name: "生命藥水", description: "回復 30 點生命（可重複購買）", price: 15, repeat: true, sold: false, relic: None },
        item(Relic::Quill, 40),
        item(Relic::Hourglass, 35),
        item(Relic::Bookmark, 30),
        item(Relic::Ink, 25),
    ]
}

/// 買東西。錢不夠或已售出時回傳 false
pub fn buy(run: &mut Run, item: &mut ShopItem) -> bool {
    if item.sold || run.coins < item.price {
        return false;
    }
    run.coins -= item.price;
    match item.relic {
        Some(r) => r.apply(run),
        None => run.hp = run.max_hp.min(run.hp + 30),
    }
    if !item.repeat {
        item.sold = true;
    }
    true
}

// ===== 巫婆的藥 =====

#[derive(Clone, Debug)]
pub struct Potion {
    pub text: String,
    pub truth: bool,
    pub kp_title: String,
    pub kp_source: String,
    pub variant: Variant,
}

/// 把題目改寫成一句敘述：正確，或刻意寫錯
pub fn statement_of(v: &Variant, truth: bool) -> String {
    let is_quote = |l: &str| l.trim_start().starts_with('>');
    let unquote = |l: &str| {
        let t = l.trim_start().trim_start_matches('>');
        t.strip_prefix(' ').unwrap_or(t).to_string()
    };
    let lines: Vec<&str> = v.question.split('\n').collect();
    let stem = lines.iter().filter(|l| is_quote(l)).map(|l| unquote(l)).collect::<Vec<_>>().join(" ");
    let q = lines.iter().filter(|l| !is_quote(l)).cloned().collect::<Vec<_>>().join(" ");
    let q = q.trim_end().trim_end_matches(['？', '?']).to_string();
    let sub = |text: &str| -> String {
        if !stem.is_empty() {
            if let Some(i) = stem.find('（').filter(|&i| stem[i + '（'.len_utf8()..].trim_start().starts_with('）')) {
                let rest = &stem[i + '（'.len_utf8()..];
                let close = rest.find('）').unwrap();
                return format!("{}「{text}」{}", &stem[..i], &rest[close + '）'.len_utf8()..]);
            }
            return format!("{stem}（{q}「{text}」）");
        }
        for pat in ["下列何者", "下列哪些"] {
            if let Some(i) = q.find(pat) {
                return format!("{}「{text}」{}", &q[..i], &q[i + pat.len()..]);
            }
        }
        if q.ends_with('是') { format!("{q}「{text}」") } else { format!("{q}？答案是「{text}」") }
    };
    let keys = v.answer.keys();
    match v.kind {
        QuestionType::Single | QuestionType::Multi => {
            let opts: Vec<_> = v.options().iter().filter(|o| keys.contains(&o.key) == truth).collect();
            let o = if v.kind == QuestionType::Single && truth { v.options().iter().find(|o| Some(&o.key) == keys.first()) } else { pick(&opts).copied() };
            sub(&o.map(|o| o.text.clone()).unwrap_or_default())
        }
        _ => {
            let mut fills: Vec<String> = v.answer.blanks().iter().map(|a| a.first().cloned().unwrap_or_default()).collect();
            if !truth && !fills.is_empty() {
                let i = below(fills.len());
                if let (true, Some(x)) = (v.kind == QuestionType::Calc || num_val(&fills[i]).is_some(), num_val(&fills[i])) {
                    let y = x * pick(&[1.5, 2.0, 0.5]).unwrap() + pick(&[0.0, 1.0, 10.0]).unwrap();
                    fills[i] = format!("{}", (y * 1000.0).round() / 1000.0);
                } else {
                    let ds: Vec<String> = v.decoys.clone().unwrap_or_default().into_iter().filter(|t| num_val(t).is_none()).collect();
                    fills[i] = pick(&ds).cloned().unwrap_or_else(|| format!("{}以外的東西", fills[i]));
                }
            }
            let mut out = String::new();
            let mut k = 0;
            let mut rest = v.question.as_str();
            while let Some(p) = rest.find("＿＿") {
                out.push_str(&rest[..p]);
                out.push_str(fills.get(k).map(String::as_str).unwrap_or(""));
                k += 1;
                rest = &rest[p + "＿＿".len()..];
            }
            out.push_str(rest);
            out
        }
    }
}

pub fn make_potions(run: &Run) -> Vec<Potion> {
    let all: Vec<(&KnowledgePoint, &Variant)> = run.kps.iter().flat_map(|k| k.variants.iter().map(move |v| (k, v))).collect();
    let picked = shuffle(&all);
    let truths = shuffle(&[true, false, random() < 0.5]);
    picked
        .into_iter()
        .take(3)
        .enumerate()
        .map(|(i, (k, v))| Potion { text: statement_of(v, truths[i]), truth: truths[i], kp_title: k.title.clone(), kp_source: k.source.clone(), variant: v.clone() })
        .collect()
}

/// 喝下一瓶藥：回傳效果說明。錯誤的敘述都列進複習清單
pub fn drink(run: &mut Run, potions: &[Potion], i: usize) -> String {
    let p = &potions[i];
    let effect = if p.truth {
        match below(4) {
            0 => {
                run.hp = run.max_hp.min(run.hp + 30);
                "生命 +30"
            }
            1 => {
                run.attack_mult *= 1.1;
                run.relics.push("巫婆的補藥（攻擊 +10%）".into());
                "攻擊 +10%"
            }
            2 => {
                run.time_bonus += 2.0;
                run.relics.push("巫婆的補藥（蓄力 +2 秒）".into());
                "蓄力時間 +2 秒"
            }
            _ => {
                run.energy = ENERGY_MAX.min(run.energy + 50);
                "氣 +50"
            }
        }
    } else {
        match below(3) {
            0 => {
                run.hp = 1.max(run.hp - 15);
                "生命 −15"
            }
            1 => {
                run.time_bonus -= 2.0;
                run.relics.push("詛咒（蓄力 −2 秒）".into());
                "詛咒：蓄力時間 −2 秒"
            }
            _ => {
                run.attack_mult *= 0.9;
                run.relics.push("詛咒（攻擊 −10%）".into());
                "詛咒：攻擊 −10%"
            }
        }
    };
    for x in potions.iter().filter(|x| !x.truth) {
        run.mistakes.push(Mistake {
            variant_id: x.variant.id.clone(), title: x.kp_title.clone(), question: x.variant.question.clone(),
            answer_text: x.variant.answer_text(), explanation: Some(format!("巫婆的錯誤敘述：{}", x.text)), source: x.kp_source.clone(), timeout: false,
        });
    }
    if p.truth { format!("藥水是甜的。**{effect}**") } else { format!("苦得要命。**{effect}**") }
}

// ===== 許願井 =====

pub const WISH_COST: u32 = 20;

/// 投一次許願：45% 知識卷軸（優先撈這局答錯過的題目）、40% 遺物、15% 回復生命
pub fn wish(run: &mut Run, scrolls: &mut Vec<String>) -> String {
    run.coins -= WISH_COST;
    let roll = random();
    if roll < 0.45 {
        let missed: Vec<&String> = run.mistakes.iter().map(|m| &m.variant_id).collect();
        let all: Vec<(&KnowledgePoint, &Variant)> = run.kps.iter().flat_map(|k| k.variants.iter().map(move |v| (k, v))).collect();
        let fresh: Vec<_> = all.iter().filter(|(_, v)| !scrolls.contains(&v.id)).cloned().collect();
        let (k, v) = all
            .iter()
            .find(|(_, v)| missed.contains(&&v.id) && !scrolls.contains(&v.id))
            .cloned()
            .or_else(|| pick(&fresh).cloned())
            .or_else(|| pick(&all).cloned())
            .unwrap();
        scrolls.push(v.id.clone());
        let mut msg = format!("撈到一卷**知識卷軸**：{}\n答案：**{}**", v.question.replace('\n', " "), v.answer_text());
        if let Some(e) = &v.explanation {
            msg.push('\n');
            msg.push_str(e);
        }
        msg.push_str(&format!("\n{}・{}", k.title, k.source));
        msg
    } else if roll < 0.85 {
        let r = *pick(&RELICS).unwrap();
        r.apply(run);
        format!("井裡浮上來一件遺物：**{}**（{}）", r.name(), r.description())
    } else {
        run.hp = run.max_hp.min(run.hp + 15);
        "井水濺到你身上，暖暖的。**生命 +15**".into()
    }
}

// ===== 精靈之泉 =====

/// 挑最難的一題（歷史正確率低、題型難），仍遵守出現次數與不連續規則
pub fn pick_hardest(run: &Run, records: &Records) -> Option<(String, Variant)> {
    let weight = |t: QuestionType| match t {
        QuestionType::Multi => 3.0,
        QuestionType::Fill => 2.5,
        QuestionType::Calc => 2.0,
        QuestionType::Single => 1.0,
    };
    let mut best: Option<(f64, String, Variant)> = None;
    for k in &run.kps {
        let m = run.monster(&k.id);
        if m.appear >= MAX_APPEAR || Some(&k.id) == run.last_kp.as_ref() {
            continue;
        }
        for v in k.variants.iter().filter(|v| !run.solved.contains(&v.id)) {
            let rate = records.q.get(&v.id).and_then(|q| q.correct_rate()).unwrap_or(0.5);
            let opts = if v.options.is_some() { v.option_count.map(f64::from).unwrap_or(v.options().len() as f64) * 0.1 } else { 0.0 };
            let score = weight(v.kind) + (1.0 - rate) * 3.0 + opts - if m.used.contains(&v.id) { 2.0 } else { 0.0 } + random() * 0.3;
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, k.id.clone(), v.clone()));
            }
        }
    }
    best.map(|(_, k, v)| (k, v))
}

/// 精靈之泉的結果
pub fn spring_result(run: &mut Run, ok: bool) {
    if ok {
        run.attack_mult *= 1.2;
        run.hp = run.max_hp;
        run.relics.push("精靈的祝福（攻擊 +20%）".into());
    } else {
        run.hp = run.max_hp.min(run.hp + 15);
    }
}

// ===== 古卷守衛 =====

pub const GUARD_ENTER: &str = "「旅人，這卷古文由我看守。讀它，然後回答我的問題。不急，我不會動手。」";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardVerdict {
    All,
    Half,
    Fail,
}

impl GuardVerdict {
    pub fn line(self) -> &'static str {
        match self {
            Self::All => "「你讀懂了每一個字的分量。這是你應得的。」",
            Self::Half => "「大致讀懂了。拿去吧，下次再仔細一點。」",
            Self::Fail => "「……門會關上。古文還在這裡，等你下次再來讀。」",
        }
    }
}

/// 解完所有封印後的獎賞
pub fn guard_reward(run: &mut Run, ok: usize, n: usize) -> (GuardVerdict, String) {
    if ok == n {
        let r = *pick(&RELICS).unwrap();
        r.apply(run);
        run.coins += 30;
        (GuardVerdict::All, format!("全部 {n} 道封印都解開了。古卷裡掉出**{}**（{}），還有 **30 枚金幣**。", r.name(), r.description()))
    } else if ok * 2 >= n {
        run.coins += 20;
        run.hp = run.max_hp.min(run.hp + 10);
        (GuardVerdict::Half, format!("解開了 {ok} / {n} 道封印。守衛給了你 **20 枚金幣**，生命 **+10**。"))
    } else {
        (GuardVerdict::Fail, format!("只解開 {ok} / {n} 道封印，守衛沒有給獎賞。不過你也沒有受傷。"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::question_bank::validate::validate;

    #[test]
    fn witch_statements_fill_blanks() {
        let b = validate(&serde_json::from_str(include_str!("../../../public/sample-banks/common-knowledge.json")).unwrap()).bank.unwrap();
        let v = &b.knowledge_point("D-01").unwrap().variants[2];
        assert_eq!(statement_of(v, true), "太陽系有8顆行星，其中最大的是木星。");
        let single = &b.knowledge_point("D-01").unwrap().variants[0];
        assert_eq!(statement_of(single, true), "太陽系中，離太陽最近的行星是「水星」");
    }
}
