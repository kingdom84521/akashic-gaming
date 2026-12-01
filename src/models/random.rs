//! 亂數。網頁裡用瀏覽器的 Math.random；在電腦上跑測試時用固定種子，結果可以重現。

#[cfg(target_arch = "wasm32")]
pub fn random() -> f64 {
    js_sys::Math::random()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn random() -> f64 {
    use std::cell::Cell;
    thread_local!(static SEED: Cell<u64> = const { Cell::new(0x9E37_79B9_7F4A_7C15) });
    SEED.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}

/// 0..n 之間的整數
pub fn below(n: usize) -> usize {
    ((random() * n as f64) as usize).min(n.saturating_sub(1))
}

pub fn shuffle<T: Clone>(items: &[T]) -> Vec<T> {
    let mut r = items.to_vec();
    for i in (1..r.len()).rev() {
        let j = below(i + 1);
        r.swap(i, j);
    }
    r
}

pub fn pick<T>(items: &[T]) -> Option<&T> {
    if items.is_empty() { None } else { Some(&items[below(items.len())]) }
}

/// 依權重抽一個
pub fn weighted_pick<T>(items: &[T], weight: impl Fn(&T) -> f64) -> Option<&T> {
    let ws: Vec<f64> = items.iter().map(&weight).collect();
    let total: f64 = ws.iter().sum();
    let mut r = random() * total;
    for (i, w) in ws.iter().enumerate() {
        r -= w;
        if r <= 0.0 {
            return Some(&items[i]);
        }
    }
    items.last()
}
