//! 存到瀏覽器（localStorage）、從瀏覽器讀回來。題庫和作答紀錄分開存。

use crate::models::answer_records::Records;
use crate::models::question_bank::Bank;

const BANK_KEY: &str = "akashic-bank-v1";
const RECORDS_KEY: &str = "akashic-records-v1";
const SOUND_KEY: &str = "akashic-sound-v1";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// 瀏覽器能不能存（無痕模式或關掉儲存時不行）
pub fn available() -> bool {
    storage().is_some_and(|s| s.set_item("akashic-probe", "1").is_ok())
}

pub fn load_bank() -> Option<Bank> {
    serde_json::from_str(&storage()?.get_item(BANK_KEY).ok()??).ok()
}

/// 存題庫。題庫太大存不下時回傳 false
pub fn save_bank(bank: Option<&Bank>) -> bool {
    let Some(s) = storage() else { return false };
    match bank {
        Some(b) => s.set_item(BANK_KEY, &serde_json::to_string(b).unwrap_or_default()).is_ok(),
        None => s.remove_item(BANK_KEY).is_ok(),
    }
}

pub fn load_records() -> Records {
    let mut r: Records = storage()
        .and_then(|s| s.get_item(RECORDS_KEY).ok().flatten())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    r.drop_timeouts();
    r
}

pub fn save_records(r: &Records) -> bool {
    storage().is_some_and(|s| s.set_item(RECORDS_KEY, &serde_json::to_string(r).unwrap_or_default()).is_ok())
}

pub fn load_sound() -> bool {
    storage().and_then(|s| s.get_item(SOUND_KEY).ok().flatten()).is_none_or(|v| v != "off")
}

pub fn save_sound(on: bool) {
    if let Some(s) = storage() {
        let _ = s.set_item(SOUND_KEY, if on { "on" } else { "off" });
    }
}
