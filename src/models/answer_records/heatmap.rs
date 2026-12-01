//! 複習熱力圖要畫的資料：顏色、每個知識點的統計，以及關係圖的位置和漸層場。

use super::records::{QuestionRecord, Records};
use crate::models::question_bank::{KnowledgePoint, Relation, Variant};

/// 複習次數：單一色相，複習 1 次 → 目前複習最多的次數（沒有固定上限）
pub const RAMP_COUNT: [&str; 5] = ["#4a3b1c", "#73591f", "#a07a25", "#cfa233", "#f4cf5e"];
/// 正確率 0–20–40–60–80–100%
pub const RAMP_RATE: [&str; 5] = ["#1f3b33", "#245b47", "#2c7d5c", "#3ca475", "#69d39b"];
/// 還沒複習
pub const NONE_COLOR: &str = "#232a3d";

fn hex(c: &str) -> [f64; 3] {
    [1, 3, 5].map(|j| u8::from_str_radix(&c[j..j + 2], 16).unwrap_or(0) as f64)
}

fn to_hex(rgb: [f64; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8)
}

pub fn mix(a: &str, b: &str, t: f64) -> String {
    let (a, b) = (hex(a), hex(b));
    to_hex([0, 1, 2].map(|j| a[j] + (b[j] - a[j]) * t.clamp(0.0, 1.0)))
}

/// t：0～1，在色階之間連續內插
pub fn ramp_at(ramp: &[&str], t: f64) -> String {
    let t = t.clamp(0.0, 1.0) * (ramp.len() - 1) as f64;
    let i = (t.floor() as usize).min(ramp.len() - 2);
    mix(ramp[i], ramp[i + 1], t - i as f64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorBy {
    Count,
    Rate,
}

/// 一題的顏色。max：目前複習最多的次數
pub fn question_color(q: Option<&QuestionRecord>, by: ColorBy, max: u32) -> String {
    match q.filter(|q| q.n > 0) {
        None => NONE_COLOR.into(),
        Some(q) => match by {
            ColorBy::Count => ramp_at(&RAMP_COUNT, if max > 1 { (q.n as f64 - 1.0) / (max as f64 - 1.0) } else { 1.0 }),
            ColorBy::Rate => RAMP_RATE[((q.correct_rate().unwrap_or(0.0) * 5.0).floor() as usize).min(4)].into(),
        },
    }
}

/// 一個知識點的統計
#[derive(Clone, Debug)]
pub struct KpSummary {
    pub variants: Vec<Variant>,
    /// 複習過幾題
    pub done: usize,
    /// 總共作答幾次
    pub n: u32,
    /// 平均每題作答幾次
    pub avg: f64,
    pub rate: Option<f64>,
}

pub fn kp_summary(k: &KnowledgePoint, records: &Records) -> KpSummary {
    let variants: Vec<Variant> = k.variants.iter().filter(|v| !v.unverified).cloned().collect();
    let qs: Vec<&QuestionRecord> = variants.iter().filter_map(|v| records.q.get(&v.id)).collect();
    let n: u32 = qs.iter().map(|q| q.n).sum();
    let done = qs.len();
    KpSummary {
        avg: if variants.is_empty() { 0.0 } else { n as f64 / variants.len() as f64 },
        rate: (done > 0).then(|| qs.iter().map(|q| q.correct_rate().unwrap_or(0.0)).sum::<f64>() / done as f64),
        variants,
        done,
        n,
    }
}

pub fn kp_color(s: &KpSummary, by: ColorBy, max: u32) -> String {
    match by {
        ColorBy::Count if s.n == 0 => NONE_COLOR.into(),
        ColorBy::Count => ramp_at(&RAMP_COUNT, if max > 1 { (s.avg.max(1.0) - 1.0) / (max as f64 - 1.0) } else { 1.0 }),
        ColorBy::Rate => match s.rate {
            None => NONE_COLOR.into(),
            Some(r) => RAMP_RATE[((r * 5.0).floor() as usize).min(4)].into(),
        },
    }
}

/// 關係強度來自題庫的 relations。weight 沒有上限也沒有單位，只看誰比誰強：
/// 把所有出現過的 weight 由小到大排名，換成 (0, 1] 的相對強度（同分同強度）。沒列出的兩個知識點＝沒有關係
pub fn relation_strengths(ids: &[String], relations: &[Relation]) -> Vec<Vec<f64>> {
    let n = ids.len();
    let mut w = vec![vec![0.0f64; n]; n];
    let idx = |id: &str| ids.iter().position(|x| x == id);
    let rels: Vec<(usize, usize, f64)> = relations.iter().filter_map(|r| Some((idx(&r.a)?, idx(&r.b)?, r.weight))).collect();
    let mut levels: Vec<f64> = rels.iter().map(|r| r.2).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    for (i, j, weight) in rels {
        let rank = levels.iter().position(|x| *x == weight).unwrap() as f64 + 1.0;
        let s = rank / levels.len() as f64;
        w[i][j] = w[i][j].max(s);
        w[j][i] = w[i][j];
    }
    w
}

/// 位置：加權力導向排版，起點是圓環內圈的角度順序；關係越強靠越近，限制在圓盤內（座標 -1～1）
pub fn relation_layout(w: &[Vec<f64>]) -> Vec<(f64, f64)> {
    let n = w.len();
    let mut p: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = (i as f64 + 0.5) / n as f64 * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            (a.cos() * 0.62, a.sin() * 0.62)
        })
        .collect();
    let rep = 0.9 / (n.max(8) as f64);
    const ITER: usize = 420;
    for it in 0..ITER {
        let cool = 1.0 - it as f64 / ITER as f64;
        let mut f = vec![(0.0, 0.0); n];
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (p[j].0 - p[i].0, p[j].1 - p[i].1);
                let d2 = dx * dx + dy * dy + 1e-4;
                let d = d2.sqrt();
                let mut force = -rep * 0.02 / d2; // 互斥
                if w[i][j] > 0.0 {
                    force += w[i][j] * (d - (0.12 + (1.0 - w[i][j]) * 0.22)) * 0.06; // 有關係就拉近，越強越近
                }
                f[i].0 += force * dx / d;
                f[i].1 += force * dy / d;
                f[j].0 -= force * dx / d;
                f[j].1 -= force * dy / d;
            }
        }
        for (pi, fi) in p.iter_mut().zip(&f) {
            let step = fi.0.hypot(fi.1);
            let lim = 0.03 * cool + 0.002;
            let k = if step > lim { lim / step } else { 1.0 };
            pi.0 += fi.0 * k;
            pi.1 += fi.1 * k;
            let r = pi.0.hypot(pi.1);
            if r > 0.86 {
                pi.0 *= 0.86 / r;
                pi.1 *= 0.86 / r;
            }
        }
    }
    p
}

/// 漸層場（沒有分格、沒有邊界線）：每個知識點像一盞燈，用高斯核往外擴散。
/// 像素的值＝附近知識點的加權平均，權重是 K^γ。γ 由附近每一對知識點的關係強度決定，而且隨位置連續變化：
/// 關係強的兩點之間 γ 小 → 兩色慢慢混在一起；關係弱的兩點之間 γ 大 → 顏色在兩點中間很快換過去（梯度陡）。
/// 回傳 G×G 的值（0～1），圓盤外是 None
pub fn relation_field(p: &[(f64, f64)], w: &[Vec<f64>], vals: &[Option<f64>], g: usize) -> Vec<Option<f64>> {
    let n = p.len();
    let mut out = vec![None; g * g];
    let idx: Vec<usize> = (0..n).filter(|&k| vals[k].is_some()).collect();
    let mut nn = 0.0;
    for i in 0..n {
        let mut b = 9.0f64;
        for j in 0..n {
            if i != j {
                b = b.min((p[i].0 - p[j].0).hypot(p[i].1 - p[j].1));
            }
        }
        nn += b;
    }
    let sig = (nn / n.max(1) as f64 * 1.1).max(0.06);
    let inv = 1.0 / (2.0 * sig * sig);
    let m = idx.len().min(8);
    let mut d2 = vec![0.0; idx.len()];
    let mut ord: Vec<usize> = (0..idx.len()).collect();
    for y in 0..g {
        for x in 0..g {
            let ux = (x as f64 + 0.5) / g as f64 * 2.0 - 1.0;
            let uy = (y as f64 + 0.5) / g as f64 * 2.0 - 1.0;
            if ux * ux + uy * uy > 1.0 {
                continue;
            }
            if idx.is_empty() {
                out[y * g + x] = Some(0.0);
                continue;
            }
            for (i, &k) in idx.iter().enumerate() {
                d2[i] = (p[k].0 - ux).powi(2) + (p[k].1 - uy).powi(2);
            }
            ord.sort_by(|a, b| d2[*a].total_cmp(&d2[*b]));
            let kk: Vec<f64> = (0..m).map(|i| (-d2[ord[i]] * inv).exp() + 1e-12).collect();
            let (mut gs, mut gw) = (0.0, 0.0);
            for a in 0..m {
                for b in a + 1..m {
                    let wt = kk[a] * kk[b];
                    gs += wt * (3.2 - 2.6 * w[idx[ord[a]]][idx[ord[b]]]);
                    gw += wt;
                }
            }
            let gam = if gw > 0.0 { gs / gw } else { 3.2 };
            let (mut s, mut ws) = (0.0, 0.0);
            for i in 0..m {
                let wt = kk[i].powf(gam);
                s += wt * vals[idx[ord[i]]].unwrap();
                ws += wt;
            }
            out[y * g + x] = Some(if ws > 0.0 { s / ws } else { 0.0 });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strengths_are_ranks_not_values() {
        let ids: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let rels = vec![Relation { a: "a".into(), b: "b".into(), weight: 1000.0 }, Relation { a: "b".into(), b: "c".into(), weight: 2.0 }];
        let w = relation_strengths(&ids, &rels);
        assert_eq!(w[0][1], 1.0);
        assert_eq!(w[1][2], 0.5);
        assert_eq!(w[0][2], 0.0);
    }

    #[test]
    fn related_points_end_up_closer() {
        let ids: Vec<String> = (0..6).map(|i| i.to_string()).collect();
        let rels = vec![Relation { a: "0".into(), b: "3".into(), weight: 5.0 }];
        let p = relation_layout(&relation_strengths(&ids, &rels));
        let d = |i: usize, j: usize| (p[i].0 - p[j].0).hypot(p[i].1 - p[j].1);
        assert!(d(0, 3) < d(1, 4));
    }

    #[test]
    fn ramp_endpoints() {
        assert_eq!(ramp_at(&RAMP_COUNT, 0.0), "#4a3b1c");
        assert_eq!(ramp_at(&RAMP_COUNT, 1.0), "#f4cf5e");
    }
}
