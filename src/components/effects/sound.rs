//! 合成音效（Web Audio），不用任何音檔。

use std::cell::RefCell;
use web_sys::{AudioContext, AudioContextState, BiquadFilterType, OscillatorType};

thread_local! {
    static CTX: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
    static ON: RefCell<bool> = const { RefCell::new(true) };
}

pub fn set_enabled(on: bool) {
    ON.with(|o| *o.borrow_mut() = on);
}

/// 瀏覽器規定要等使用者點過畫面才能出聲，所以在第一次點擊時呼叫
pub fn unlock() {
    CTX.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = AudioContext::new().ok();
        }
        if let Some(ctx) = c.as_ref() {
            if ctx.state() == AudioContextState::Suspended {
                let _ = ctx.resume();
            }
        }
    });
}

fn with_ctx(f: impl FnOnce(&AudioContext)) {
    if !ON.with(|o| *o.borrow()) {
        return;
    }
    CTX.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            f(ctx)
        }
    });
}

fn tone(freq: f32, dur: f64, kind: OscillatorType, gain: f32, to: Option<f32>, delay: f64) {
    with_ctx(|c| {
        let t = c.current_time() + delay;
        let (Ok(o), Ok(a)) = (c.create_oscillator(), c.create_gain()) else { return };
        o.set_type(kind);
        let _ = o.frequency().set_value_at_time(freq, t);
        if let Some(f2) = to {
            let _ = o.frequency().exponential_ramp_to_value_at_time(f2, t + dur);
        }
        let _ = a.gain().set_value_at_time(gain, t);
        let _ = a.gain().exponential_ramp_to_value_at_time(0.001, t + dur);
        let _ = o.connect_with_audio_node(&a).and_then(|_| a.connect_with_audio_node(&c.destination()));
        let _ = o.start_with_when(t);
        let _ = o.stop_with_when(t + dur + 0.02);
    });
}

fn noise(dur: f64, gain: f32, highpass: f32, delay: f64) {
    with_ctx(|c| {
        let t = c.current_time() + delay;
        let n = (c.sample_rate() as f64 * dur) as u32;
        let Ok(buf) = c.create_buffer(1, n.max(1), c.sample_rate()) else { return };
        let mut data: Vec<f32> = (0..n).map(|i| ((js_sys::Math::random() * 2.0 - 1.0) * (1.0 - i as f64 / n as f64)) as f32).collect();
        let _ = buf.copy_to_channel(&mut data, 0);
        let (Ok(s), Ok(f), Ok(a)) = (c.create_buffer_source(), c.create_biquad_filter(), c.create_gain()) else { return };
        f.set_type(BiquadFilterType::Highpass);
        f.frequency().set_value(highpass);
        s.set_buffer(Some(&buf));
        a.gain().set_value(gain);
        let _ = s.connect_with_audio_node(&f).and_then(|_| f.connect_with_audio_node(&a)).and_then(|_| a.connect_with_audio_node(&c.destination()));
        let _ = s.start_with_when(t);
    });
}

use OscillatorType::{Sawtooth as Saw, Sine, Square, Triangle as Tri};

pub fn select() { tone(660.0, 0.06, Tri, 0.06, None, 0.0) }
pub fn place() { tone(880.0, 0.08, Tri, 0.07, None, 0.0); tone(1320.0, 0.1, Sine, 0.04, None, 0.04) }
pub fn whoosh() { noise(0.18, 0.12, 2000.0, 0.0) }
pub fn hit() { noise(0.12, 0.3, 300.0, 0.0); tone(160.0, 0.18, Square, 0.12, Some(60.0), 0.0) }
pub fn crit() { noise(0.2, 0.35, 200.0, 0.0); tone(880.0, 0.12, Saw, 0.1, Some(1760.0), 0.0); tone(220.0, 0.3, Square, 0.12, Some(55.0), 0.05) }
pub fn wrong() { tone(300.0, 0.35, Saw, 0.12, Some(90.0), 0.0) }
pub fn tick() { tone(1200.0, 0.04, Square, 0.05, None, 0.0) }
pub fn enemy_hit() { noise(0.3, 0.4, 100.0, 0.0); tone(110.0, 0.4, Saw, 0.18, Some(40.0), 0.0) }
pub fn charge() { tone(200.0, 0.5, Saw, 0.05, Some(600.0), 0.0) }
pub fn weak() { tone(1500.0, 0.15, Sine, 0.08, Some(2200.0), 0.0); tone(990.0, 0.3, Tri, 0.06, None, 0.1) }
pub fn spin() { tone(180.0, 1.1, Saw, 0.07, Some(1400.0), 0.0); noise(1.1, 0.06, 3000.0, 0.0) }
pub fn ult() { tone(110.0, 0.8, Saw, 0.2, Some(55.0), 0.0); tone(660.0, 0.6, Tri, 0.15, Some(1320.0), 0.0); noise(0.6, 0.3, 150.0, 0.0) }
pub fn shatter() {
    noise(0.7, 0.35, 3500.0, 0.0);
    for (i, f) in [2400.0, 1900.0, 2900.0, 1500.0].into_iter().enumerate() {
        tone(f, 0.25, Tri, 0.06, Some(f * 0.6), i as f64 * 0.05);
    }
}
pub fn glitch() {
    for d in [0.0, 0.15, 0.3, 0.5] {
        tone(80.0 + js_sys::Math::random() as f32 * 400.0, 0.08, Square, 0.08, None, d);
    }
}
pub fn die() {
    for (i, f) in [523.0, 659.0, 784.0, 1047.0].into_iter().enumerate() {
        tone(f, 0.18, Tri, 0.1, None, i as f64 * 0.07);
    }
    noise(0.4, 0.15, 1500.0, 0.0)
}
pub fn boss() { tone(55.0, 1.6, Saw, 0.22, Some(40.0), 0.0); noise(1.2, 0.15, 60.0, 0.0); tone(82.0, 1.4, Square, 0.08, Some(50.0), 0.2) }
pub fn freeze() { tone(1800.0, 0.5, Sine, 0.08, Some(600.0), 0.0); tone(2400.0, 0.4, Sine, 0.05, Some(900.0), 0.05) }
pub fn insight() { tone(500.0, 0.2, Tri, 0.08, Some(1000.0), 0.0) }
pub fn win() {
    for (i, f) in [392.0, 523.0, 659.0, 784.0, 1047.0].into_iter().enumerate() {
        tone(f, 0.25, Tri, 0.12, None, i as f64 * 0.1);
    }
}
pub fn lose() {
    for (i, f) in [392.0, 330.0, 262.0, 196.0].into_iter().enumerate() {
        tone(f, 0.35, Saw, 0.08, None, i as f64 * 0.16);
    }
}
