//! 匯入題庫時的格式檢查。錯誤會擋下匯入；警告只是提醒，題庫照樣可以用。
//! 每一條訊息都寫出位置和怎麼改，使用者可以把錯誤清單整段貼回 AI 請它修。

use super::grading::{norm, num_val};
use super::schema::*;
use super::text_format::{image_refs, is_data_image};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub path: String,
    pub msg: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    /// 沒有錯誤時才有
    pub bank: Option<Bank>,
}

const KEYS: [&str; 12] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L"];
const POOL_MAX: usize = 12;
const OC_HELP: &str = "例如 \"optionCount\": {\"single\": 4, \"multi\": 5}，代表單選題每題顯示 4 個選項、多選題顯示 5 個（可以填 2～6）";

fn valid_id(s: &str) -> bool {
    let n = s.chars().count();
    (1..=60).contains(&n) && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.:@+~-".contains(c))
}

fn show(v: Option<&Value>) -> String {
    match v {
        None => "（沒有填）".into(),
        Some(x) => {
            let t = x.to_string();
            if t.chars().count() > 60 { format!("{}…", t.chars().take(60).collect::<String>()) } else { t }
        }
    }
}

fn non_empty_str(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

fn count_ok(v: Option<&Value>) -> Option<u8> {
    v.and_then(Value::as_u64).filter(|n| (2..=6).contains(n) && v.unwrap().is_u64()).map(|n| n as u8)
}

/// 「＿」寫法不一致（___、＿＿＿、單個＿）時統一成「＿＿」
fn normalize_blanks(q: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = q.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '_' || c == '＿' {
            let mut j = i;
            while j < chars.len() && chars[j] == c {
                j += 1;
            }
            let run = j - i;
            if c == '＿' || run >= 2 {
                out.push_str("＿＿");
            } else {
                out.push(c);
            }
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

struct Ctx {
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}
impl Ctx {
    fn err(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.errors.push(Issue { path: path.into(), msg: msg.into() });
    }
    fn warn(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.warnings.push(Issue { path: path.into(), msg: msg.into() });
    }
}

pub fn validate(raw: &Value) -> Report {
    let mut c = Ctx { errors: vec![], warnings: vec![] };
    let Some(root) = raw.as_object() else {
        c.err("（最外層）", "最外層必須是一個物件 { ... }，裡面要有 knowledgePoints");
        return Report { errors: c.errors, warnings: c.warnings, bank: None };
    };
    match root.get("schemaVersion") {
        None => c.warn("schemaVersion", "沒有寫 schemaVersion，視為 1"),
        Some(v) if v.as_u64() == Some(1) => {}
        Some(v) => c.err("schemaVersion", format!("只支援 1，目前是 {}", show(Some(v)))),
    }
    let title = non_empty_str(root.get("title")).map(|s| s.trim().to_string());
    let mut images = BTreeMap::new();
    if let Some(imgs) = root.get("images") {
        match imgs.as_object() {
            None => c.err("images", "必須是物件，例如 {\"fig-01\": \"data:image/png;base64,...\"}"),
            Some(m) => {
                for (id, d) in m {
                    let p = format!("images.{id}");
                    let s = d.as_str().map(str::trim);
                    if !valid_id(id) {
                        c.err(p, "圖片代號只能用英數字和 - _ . : @ + ~");
                    } else if !s.is_some_and(is_data_image) {
                        let http = s.is_some_and(|x| x.starts_with("http:") || x.starts_with("https:"));
                        c.err(p, format!("必須是 data:image/png（或 jpeg、gif、webp、svg+xml）;base64,... 格式的字串{}",
                            if http { "；網頁無法載入 http 網址的圖片，請把圖片轉成 data URI，或匯入後到題庫頁上傳" } else { "" }));
                    } else {
                        let s = s.unwrap();
                        if s.len() > 400_000 {
                            c.warn(p, "這張圖片很大（超過約 300 KB），題庫儲存和載入會變慢");
                        }
                        images.insert(id.clone(), s.to_string());
                    }
                }
            }
        }
    }
    let mut passages = BTreeMap::new();
    if let Some(ps) = root.get("passages") {
        match ps.as_object() {
            None => c.err("passages", "必須是物件，例如 {\"P01\": {\"title\": \"...\", \"source\": \"...\", \"text\": \"...\"}}"),
            Some(m) => {
                for (id, p) in m {
                    let pp = format!("passages.{id}");
                    if !valid_id(id) {
                        c.err(pp, "文章代號只能用英數字和 - _ . : @ + ~");
                        continue;
                    }
                    let Some(o) = p.as_object() else {
                        c.err(pp, "必須寫成 {\"title\": \"...\", \"source\": \"...\", \"text\": \"...\"}");
                        continue;
                    };
                    let Some(text) = non_empty_str(o.get("text")) else {
                        c.err(format!("{pp}.text"), "必須是非空字串（文章全文，段落之間空一行）");
                        continue;
                    };
                    if o.get("title").is_some_and(|t| !t.is_string()) {
                        c.err(format!("{pp}.title"), "必須是字串");
                    }
                    if o.get("source").is_some_and(|t| !t.is_string()) {
                        c.err(format!("{pp}.source"), "必須是字串");
                    }
                    if non_empty_str(o.get("source")).is_none() {
                        c.warn(format!("{pp}.source"), "沒有寫出處。引用別人的文章時，請寫上作者、篇名和來源");
                    }
                    if text.chars().count() > 6000 {
                        c.warn(format!("{pp}.text"), "文章超過 6000 字，在手機上會很難讀");
                    }
                    passages.insert(id.clone(), Passage {
                        title: non_empty_str(o.get("title")).map(|t| t.trim().to_string()).unwrap_or_else(|| id.clone()),
                        source: o.get("source").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                        text: text.replace("\r\n", "\n").replace('\r', "\n").trim().to_string(),
                    });
                }
            }
        }
    }
    let kps_raw = root.get("knowledgePoints").and_then(Value::as_array);
    let has_choice = kps_raw.is_some_and(|ks| {
        ks.iter().any(|k| {
            k.get("variants").and_then(Value::as_array).is_some_and(|vs| {
                vs.iter().any(|v| matches!(v.get("type").and_then(Value::as_str), Some("single" | "multi")))
            })
        })
    });
    let raw_oc = root.get("optionCount");
    let mut option_count = None;
    if let Some(oc) = raw_oc {
        match oc.as_object() {
            None => c.err("optionCount", format!("必須是物件，{OC_HELP}")),
            Some(m) => {
                let mut out = OptionCount::default();
                for (t, n) in m {
                    if t != "single" && t != "multi" {
                        c.warn(format!("optionCount.{t}"), "只有 single 和 multi 需要選項數，已忽略");
                        continue;
                    }
                    match count_ok(Some(n)) {
                        None => c.err(format!("optionCount.{t}"), format!("必須是 2～6 的整數，目前是 {}", show(Some(n)))),
                        Some(n) => {
                            if t == "single" { out.single = Some(n) } else { out.multi = Some(n) }
                        }
                    }
                }
                option_count = Some(out);
            }
        }
    }
    if title.is_none() {
        c.warn("title", "沒有題庫名稱，先叫它「我的題庫」");
    }
    if has_choice && raw_oc.is_none() {
        c.warn("optionCount", format!("題庫最外層沒有 optionCount。每一題都要自己寫 optionCount，不然會被擋下來。{OC_HELP}"));
    }
    let Some(kps_raw) = kps_raw.filter(|k| !k.is_empty()) else {
        c.err("knowledgePoints", "必須是至少有 1 個知識點的陣列");
        return Report { errors: c.errors, warnings: c.warnings, bank: None };
    };
    let mut missing_refs = BTreeSet::new();
    let mut kp_ids = HashSet::new();
    let mut v_ids = HashSet::new();
    let mut kps = Vec::new();
    for (ki, k) in kps_raw.iter().enumerate() {
        let kid = non_empty_str(k.get("id"));
        let kp_ = format!("knowledgePoints[{ki}]{}", kid.map(|i| format!("（id: {i}）")).unwrap_or_default());
        let Some(ko) = k.as_object() else {
            c.err(kp_, "每個知識點必須是一個物件");
            continue;
        };
        match kid {
            Some(id) if valid_id(id) => {
                if !kp_ids.insert(id.to_string()) {
                    c.err(format!("{kp_}.id"), format!("和前面的知識點重複了：{id}"));
                }
            }
            _ => c.err(format!("{kp_}.id"), format!("必須是 1～60 字的英數字（可用 - _ . : @ + ~），目前是 {}", show(ko.get("id")))),
        }
        let ktitle = non_empty_str(ko.get("title"));
        match ktitle {
            None => c.err(format!("{kp_}.title"), "必須是非空字串（知識點名稱）"),
            Some(t) if t.chars().count() > 16 => c.warn(format!("{kp_}.title"), "名稱超過 16 字，在怪物卡上可能會擠"),
            _ => {}
        }
        if ko.get("source").is_some_and(|s| !s.is_string()) {
            c.err(format!("{kp_}.source"), "必須是字串");
        }
        let Some(vs) = ko.get("variants").and_then(Value::as_array).filter(|v| !v.is_empty()) else {
            c.err(format!("{kp_}.variants"), "必須是 1～6 個問法的陣列");
            continue;
        };
        if vs.len() > 6 {
            c.err(format!("{kp_}.variants"), format!("最多 6 個問法，目前有 {} 個，請拆成兩個知識點", vs.len()));
        }
        let mut out = KnowledgePoint {
            id: kid.unwrap_or("").to_string(),
            title: ktitle.map(|t| t.trim().to_string()).unwrap_or_default(),
            source: ko.get("source").and_then(Value::as_str).unwrap_or("").to_string(),
            variants: vec![],
        };
        for (vi, v) in vs.iter().enumerate() {
            let vid = non_empty_str(v.get("id"));
            let p = format!("{kp_}.variants[{vi}]{}", vid.map(|i| format!("（id: {i}）")).unwrap_or_default());
            if let Some(nv) = variant(&mut c, &p, v, vid, &mut v_ids, &out, option_count, raw_oc, &passages, &images, &mut missing_refs) {
                out.variants.push(nv);
            }
        }
        kps.push(out);
    }
    if !missing_refs.is_empty() {
        let list: Vec<_> = missing_refs.iter().take(8).cloned().collect();
        c.warn("images", format!("有 {} 張圖片還沒提供（{}{}）。匯入後到題庫頁上傳，上傳前用到這些圖的題目不會出題",
            missing_refs.len(), list.join("、"), if missing_refs.len() > 8 { "…" } else { "" }));
    }
    let playable = kps.iter().filter(|k| k.variants.iter().any(|v| !v.unverified && v.passage.is_none())).count();
    if c.errors.is_empty() && playable < 2 {
        c.err("knowledgePoints", format!("可以出題的知識點只有 {playable} 個，至少要 2 個（同一隻怪物不能連續出手）"));
    }
    if c.errors.is_empty() && playable < 4 {
        c.warn("knowledgePoints", format!("可以出題的知識點只有 {playable} 個，關卡會很短"));
    }
    let mut relations: Vec<Relation> = vec![];
    if let Some(rels) = root.get("relations") {
        match rels.as_array() {
            None => c.err("relations", "必須是陣列，例如 [{\"a\": \"K01\", \"b\": \"K02\", \"weight\": 3}]"),
            Some(rs) => {
                let mut seen: HashMap<(String, String), usize> = HashMap::new();
                for (ri, r) in rs.iter().enumerate() {
                    let rp = format!("relations[{ri}]");
                    let Some(o) = r.as_object() else {
                        c.err(rp, "必須寫成 {\"a\": \"知識點 id\", \"b\": \"知識點 id\", \"weight\": 數字}");
                        continue;
                    };
                    let a = o.get("a").and_then(Value::as_str).filter(|a| kp_ids.contains(*a));
                    let b = o.get("b").and_then(Value::as_str).filter(|b| kp_ids.contains(*b));
                    let (Some(a), Some(b)) = (a, b) else {
                        if a.is_none() {
                            c.err(format!("{rp}.a"), format!("找不到知識點 {}", show(o.get("a"))));
                        } else {
                            c.err(format!("{rp}.b"), format!("找不到知識點 {}", show(o.get("b"))));
                        }
                        continue;
                    };
                    if a == b {
                        c.err(rp, "a 和 b 是同一個知識點");
                        continue;
                    }
                    let Some(w) = o.get("weight").and_then(Value::as_f64).filter(|w| w.is_finite() && *w > 0.0) else {
                        c.err(format!("{rp}.weight"), format!("必須是大於 0 的數字（沒有上限，越大表示關係越強），目前是 {}", show(o.get("weight"))));
                        continue;
                    };
                    let key = if a < b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) };
                    if let Some(&i) = seen.get(&key) {
                        c.warn(rp, format!("{a} 和 {b} 的關係寫了兩次，用比較大的 weight"));
                        relations[i].weight = relations[i].weight.max(w);
                        continue;
                    }
                    seen.insert(key, relations.len());
                    relations.push(Relation { a: a.into(), b: b.into(), weight: w });
                }
            }
        }
    }
    let bank = c.errors.is_empty().then(|| Bank {
        schema_version: 1,
        title: title.unwrap_or_else(|| "我的題庫".into()),
        option_count,
        knowledge_points: kps,
        images,
        passages,
        relations,
    });
    Report { errors: c.errors, warnings: c.warnings, bank }
}

#[allow(clippy::too_many_arguments)]
fn variant(
    c: &mut Ctx, p: &str, v: &Value, vid: Option<&str>, v_ids: &mut HashSet<String>, kp: &KnowledgePoint,
    bank_oc: Option<OptionCount>, raw_oc: Option<&Value>, passages: &BTreeMap<String, Passage>,
    images: &BTreeMap<String, String>, missing_refs: &mut BTreeSet<String>,
) -> Option<Variant> {
    let Some(o) = v.as_object() else {
        c.err(p, "每個問法必須是一個物件");
        return None;
    };
    match vid {
        Some(id) if valid_id(id) => {
            if !v_ids.insert(id.to_string()) {
                c.err(format!("{p}.id"), format!("和其他問法重複了：{id}（問法的 id 必須全題庫唯一）"));
            }
        }
        _ => c.err(format!("{p}.id"), format!("必須是 1～60 字的英數字（可用 - _ . : @ + ~），目前是 {}", show(o.get("id")))),
    }
    let kind = match o.get("type").and_then(Value::as_str) {
        Some("single") => QuestionType::Single,
        Some("multi") => QuestionType::Multi,
        Some("fill") => QuestionType::Fill,
        Some("calc") => QuestionType::Calc,
        _ => {
            c.err(format!("{p}.type"), format!("只能是 \"single\"、\"multi\"、\"fill\"、\"calc\"，目前是 {}", show(o.get("type"))));
            return None;
        }
    };
    let Some(q) = non_empty_str(o.get("question")) else {
        c.err(format!("{p}.question"), "必須是非空字串");
        return None;
    };
    let mut question = q.trim().to_string();
    if matches!(kind, QuestionType::Fill | QuestionType::Calc) {
        let fixed = normalize_blanks(&question);
        if fixed != question {
            c.warn(format!("{p}.question"), "空格的寫法已自動統一成「＿＿」");
            question = fixed;
        }
    }
    let origin = match o.get("origin").and_then(Value::as_str) {
        Some("original") => Origin::Original,
        _ => Origin::Generated,
    };
    if o.get("origin").is_some_and(|x| !matches!(x.as_str(), Some("original" | "generated"))) {
        c.err(format!("{p}.origin"), format!("只能是 \"original\" 或 \"generated\"，目前是 {}", show(o.get("origin"))));
    }
    let mut nv = Variant {
        id: vid.unwrap_or("").to_string(), kind, question, origin, explanation: None, axis: None, difficulty: None,
        passage: None, unverified: false, partial_credit: None, options: None, option_count: None, pool: false,
        answer: Answer::Keys(vec![]), decoys: None, unordered: false,
    };
    if let Some(e) = o.get("explanation") {
        match e.as_str() {
            Some(s) => nv.explanation = Some(s.to_string()),
            None => c.err(format!("{p}.explanation"), "必須是字串"),
        }
    }
    if let Some(a) = o.get("axis") {
        match a.as_str() {
            None => c.err(format!("{p}.axis"), "必須是字串（這一題考的判別軸）"),
            Some(s) if !s.trim().is_empty() => {
                let s = s.trim().to_string();
                if kp.variants.iter().any(|x| x.axis.as_deref() == Some(&s)) {
                    c.warn(format!("{p}.axis"), format!("和同一個知識點裡的另一題都考「{s}」，同一條判別軸只要一題就好"));
                }
                nv.axis = Some(s);
            }
            _ => {}
        }
    }
    if let Some(d) = o.get("difficulty") {
        match d.as_u64().filter(|n| (1..=5).contains(n) && d.is_u64()) {
            Some(n) => nv.difficulty = Some(n as u8),
            None => c.err(format!("{p}.difficulty"), format!("必須是 1～5 的整數，目前是 {}", show(Some(d)))),
        }
    }
    if let Some(ps) = o.get("passage") {
        match ps.as_str().filter(|s| !s.is_empty()) {
            None => c.err(format!("{p}.passage"), "必須是 passages 裡的文章代號（字串）"),
            Some(id) if !passages.contains_key(id) => c.err(format!("{p}.passage"), format!("找不到文章 {}，請在最外層的 passages 裡加上這篇文章", show(Some(ps)))),
            Some(id) => nv.passage = Some(id.to_string()),
        }
    }
    if let Some(u) = o.get("unverified") {
        match u.as_bool() {
            None => c.err(format!("{p}.unverified"), "必須是 true 或 false"),
            Some(b) => nv.unverified = b,
        }
    }
    if let Some(pc) = o.get("partialCredit") {
        match pc.as_bool() {
            None => c.err(format!("{p}.partialCredit"), "必須是 true 或 false"),
            Some(b) if kind.is_ultimate() => nv.partial_credit = Some(b),
            Some(_) => c.warn(format!("{p}.partialCredit"), "只有多選和填充題會用到，這一題會忽略"),
        }
    }
    if kind.has_options() {
        if !choice(c, p, o, &mut nv, bank_oc, raw_oc) {
            return None;
        }
    } else if !blanks(c, p, o, &mut nv) {
        return None;
    }
    let mut check = |path: String, t: &str| {
        for r in image_refs(t) {
            if let Some(id) = r.strip_prefix("img:") {
                if !valid_id(id) {
                    c.err(path.clone(), format!("圖片代號 \"{id}\" 只能用英數字和 - _ . : @ + ~"));
                } else if !images.contains_key(id) {
                    missing_refs.insert(id.to_string());
                }
            } else if r.to_ascii_lowercase().starts_with("http") {
                c.err(path.clone(), format!("圖片 \"{r}\" 是外部網址，網頁無法載入。請改成 ![說明](img:代號)，匯入後在題庫頁上傳圖片"));
            } else if !is_data_image(&r) {
                c.err(path.clone(), format!("圖片 \"{r}\" 格式不對，只能是 img:代號 或 data:image/...;base64,..."));
            }
        }
    };
    check(format!("{p}.question"), &nv.question.clone());
    for (oi, op) in nv.options().to_vec().iter().enumerate() {
        check(format!("{p}.options[{oi}].text"), &op.text);
    }
    if let Some(e) = nv.explanation.clone() {
        check(format!("{p}.explanation"), &e);
    }
    for a in nv.answer.blanks().iter().flatten() {
        check(format!("{p}.answer"), a);
    }
    for d in nv.decoys.clone().unwrap_or_default() {
        check(format!("{p}.decoys"), &d);
    }
    Some(nv)
}

fn choice(c: &mut Ctx, p: &str, o: &Map<String, Value>, nv: &mut Variant, bank_oc: Option<OptionCount>, raw_oc: Option<&Value>) -> bool {
    let tn = nv.kind.name();
    if o.get("pool").is_some_and(|x| !x.is_boolean()) {
        c.err(format!("{p}.pool"), "必須是 true 或 false");
    }
    let is_pool = o.get("pool").and_then(Value::as_bool) == Some(true);
    let key = if nv.kind == QuestionType::Single { "single" } else { "multi" };
    let mut n = bank_oc.and_then(|oc| if nv.kind == QuestionType::Single { oc.single } else { oc.multi });
    let raw_has = raw_oc.and_then(|r| r.get(key)).is_some();
    if let Some(x) = o.get("optionCount") {
        match count_ok(Some(x)) {
            None => {
                c.err(format!("{p}.optionCount"), format!("必須是 2～6 的整數，目前是 {}", show(Some(x))));
                return false;
            }
            Some(k) => n = Some(k),
        }
    }
    let Some(n) = n else {
        if !raw_has {
            c.err(format!("{p}.optionCount"), format!("這題是{tn}題，但題庫沒有寫{tn}題要顯示幾個選項。請在最外層加上 optionCount，{OC_HELP}；個別題目也可以自己寫 \"optionCount\": 數字"));
        }
        return false;
    };
    let n = n as usize;
    let opts = o.get("options").and_then(Value::as_array);
    let len = opts.map(|a| a.len());
    let shown = len.unwrap_or(0);
    if !is_pool && len != Some(n) {
        c.err(format!("{p}.options"), format!("{tn}題要顯示 {n} 個選項，這題有 {shown} 個。選項比較多、想每次隨機挑 {n} 個的話，加上 \"pool\": true"));
        return false;
    }
    if is_pool && (shown <= n || shown > POOL_MAX) {
        c.err(format!("{p}.options"), format!("\"pool\": true 的題目，選項要多於顯示數量（{n} 個）、最多 {POOL_MAX} 個，這題有 {shown} 個"));
        return false;
    }
    let mut keys: Vec<String> = vec![];
    let mut out = vec![];
    for (oi, op) in opts.unwrap().iter().enumerate() {
        let Some(oo) = op.as_object() else {
            c.err(format!("{p}.options[{oi}]"), "必須寫成 {\"key\": \"A\", \"text\": \"選項內容\"}");
            continue;
        };
        let k = oo.get("key").and_then(Value::as_str).filter(|k| KEYS.contains(k));
        match k {
            None => c.err(format!("{p}.options[{oi}].key"), format!("只能是 A～L，目前是 {}", show(oo.get("key")))),
            Some(k) if keys.iter().any(|x| x == k) => c.err(format!("{p}.options[{oi}].key"), format!("選項代號重複了：{k}")),
            Some(k) => keys.push(k.to_string()),
        }
        if non_empty_str(oo.get("text")).is_none() {
            c.err(format!("{p}.options[{oi}].text"), "必須是非空字串");
        }
        if let Some(k) = k {
            out.push(ChoiceOption { key: k.into(), text: oo.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string() });
        }
    }
    let texts: HashSet<_> = out.iter().map(|x| x.text.clone()).collect();
    if texts.len() != out.len() {
        c.warn(format!("{p}.options"), "有兩個選項的文字一模一樣");
    }
    nv.options = Some(out);
    let mut ans: Vec<String> = match o.get("answer") {
        Some(Value::String(s)) => {
            c.warn(format!("{p}.answer"), "answer 應該是陣列，已自動包成陣列");
            vec![s.clone()]
        }
        Some(Value::Array(a)) if !a.is_empty() => a.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect(),
        other => {
            c.err(format!("{p}.answer"), format!("必須是選項代號的陣列，例如 [\"B\"]，目前是 {}", show(other)));
            return false;
        }
    };
    let bad: Vec<_> = ans.iter().filter(|a| !keys.contains(a)).cloned().collect();
    if !bad.is_empty() {
        c.err(format!("{p}.answer"), format!("answer 裡的 {} 不是這題的選項代號（這題的選項是 {}）", serde_json::to_string(&bad).unwrap(), keys.join("、")));
    }
    if ans.iter().collect::<HashSet<_>>().len() != ans.len() {
        c.err(format!("{p}.answer"), "answer 裡有重複的選項代號");
    }
    let wrong = keys.len().saturating_sub(ans.len());
    let ans_show = serde_json::to_string(&ans).unwrap();
    if nv.kind == QuestionType::Single && !is_pool && ans.len() != 1 {
        c.err(format!("{p}.answer"), format!("單選題的 answer 必須剛好 1 個選項代號，目前是 {ans_show}。如果答案不只一個，請把 type 改成 \"multi\""));
    }
    if nv.kind == QuestionType::Single && is_pool && wrong < n - 1 {
        c.err(format!("{p}.options"), format!("單選題每次要顯示 1 個正解和 {} 個錯誤選項，但錯誤選項只有 {wrong} 個", n - 1));
    }
    if nv.kind == QuestionType::Multi && ans.len() < 2 {
        c.err(format!("{p}.answer"), format!("多選題的 answer 至少要 2 個選項代號，目前是 {ans_show}。如果只有一個答案，請把 type 改成 \"single\""));
    }
    if nv.kind == QuestionType::Multi && !is_pool && ans.len() == keys.len() {
        c.warn(format!("{p}.answer"), "所有選項都是正解，這題在遊戲裡沒有鑑別度");
    }
    if nv.kind == QuestionType::Multi && is_pool && ans.len() >= 2 && 2.max(n.saturating_sub(wrong)) > ans.len().min(n - 1) {
        c.err(format!("{p}.options"), format!("多選題每次要顯示 {n} 個選項，其中至少 2 個正解、至少 1 個錯誤選項；這題的正解有 {} 個、錯誤選項有 {wrong} 個，湊不出來", ans.len()));
    }
    nv.option_count = Some(n as u8);
    nv.pool = is_pool;
    ans.dedup();
    nv.answer = Answer::Keys(ans);
    if o.contains_key("decoys") || o.contains_key("unordered") {
        c.warn(p, "decoys、unordered 只用於填充題，這一題會忽略");
    }
    true
}

fn blanks(c: &mut Ctx, p: &str, o: &Map<String, Value>, nv: &mut Variant) -> bool {
    if o.contains_key("options") {
        c.warn(format!("{p}.options"), "填充、計算題不需要 options，已忽略");
    }
    let raw = o.get("answer");
    let as_text = |x: &Value| -> Option<String> {
        match x {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    };
    let groups: Vec<Value> = match raw {
        Some(Value::Array(a)) if !a.is_empty() && a.iter().all(|x| x.is_string() || x.is_number()) => {
            c.warn(format!("{p}.answer"), "每個空格應該寫成一個陣列，已自動轉成 [[...], [...]] 的形式");
            a.iter().map(|x| Value::Array(vec![x.clone()])).collect()
        }
        Some(Value::Array(a)) if !a.is_empty() => a.clone(),
        other => {
            c.err(format!("{p}.answer"), format!("必須是「每個空格一個陣列」的形式，例如 [[\"8\",\"八\"],[\"木星\"]]，目前是 {}", show(other)));
            return false;
        }
    };
    let blanks_in_q = nv.question.matches("＿＿").count();
    if blanks_in_q != groups.len() {
        c.err(format!("{p}.question"), format!("題目裡有 {blanks_in_q} 個「＿＿」空格，但 answer 有 {} 組答案，兩者數量必須一樣", groups.len()));
    }
    let mut ans = vec![];
    for (ai, alts) in groups.iter().enumerate() {
        let Some(alts) = alts.as_array().filter(|a| !a.is_empty()) else {
            c.err(format!("{p}.answer[{ai}]"), format!("第 {} 個空格的答案必須是非空陣列，例如 [\"木星\"]", ai + 1));
            ans.push(vec![]);
            continue;
        };
        let mut group = vec![];
        for (j, a) in alts.iter().enumerate() {
            match as_text(a).filter(|t| !t.trim().is_empty()) {
                None => {
                    c.err(format!("{p}.answer[{ai}][{j}]"), "答案必須是非空字串");
                    group.push(String::new());
                }
                Some(t) => {
                    if nv.kind == QuestionType::Calc && num_val(&t).is_none() {
                        c.err(format!("{p}.answer[{ai}][{j}]"), format!("計算題的答案必須是數字，目前是 {}（不要加單位，單位寫在題目裡）", show(Some(a))));
                    }
                    group.push(t.trim().to_string());
                }
            }
        }
        ans.push(group);
    }
    if nv.kind == QuestionType::Fill {
        if let Some(u) = o.get("unordered") {
            match u.as_bool() {
                None => c.err(format!("{p}.unordered"), "必須是 true 或 false"),
                Some(b) => nv.unordered = b,
            }
        }
        match o.get("decoys") {
            None => c.warn(format!("{p}.decoys"), "沒有干擾選項，遊戲會從其他題目的答案自動挑，效果可能比較差"),
            Some(d) => {
                let list: Option<Vec<String>> = d.as_array().and_then(|a| a.iter().map(|x| as_text(x).filter(|t| !t.trim().is_empty())).collect());
                match list {
                    None => c.err(format!("{p}.decoys"), "必須是字串陣列"),
                    Some(ds) => {
                        let all: Vec<String> = ans.iter().flatten().map(|s| norm(s)).collect();
                        let ds: Vec<String> = ds.into_iter().map(|s| s.trim().to_string()).collect();
                        let clash: Vec<_> = ds.iter().filter(|d| all.contains(&norm(d))).cloned().collect();
                        if !clash.is_empty() {
                            c.warn(format!("{p}.decoys"), format!("干擾選項 {} 和正解一樣，已移除", serde_json::to_string(&clash).unwrap()));
                        }
                        let mut uniq = vec![];
                        for d in ds.into_iter().filter(|d| !all.contains(&norm(d))) {
                            if !uniq.contains(&d) {
                                uniq.push(d);
                            }
                        }
                        nv.decoys = Some(uniq);
                    }
                }
            }
        }
    } else if o.contains_key("decoys") || o.contains_key("unordered") {
        c.warn(p, "decoys、unordered 只用於填充題，這一題會忽略");
    }
    nv.answer = Answer::Blanks(ans);
    true
}

/// JSON 本身解析失敗時，指出大概在哪裡
pub fn parse_error_hint(text: &str, e: &serde_json::Error) -> String {
    let line = e.line();
    let col = e.column();
    let snippet: String = text.lines().nth(line.saturating_sub(1)).unwrap_or("").chars().skip(col.saturating_sub(30)).take(60).collect();
    let trimmed = text.trim_start();
    let hint = if trimmed.starts_with("```") {
        "（開頭有 ``` 程式碼區塊標記，請只保留 JSON 本身）"
    } else if !trimmed.starts_with('{') {
        "（JSON 必須以 { 開頭，前面不能有說明文字）"
    } else {
        ""
    };
    format!("{e}；第 {line} 行第 {col} 個字附近：「{snippet}」{hint}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        serde_json::from_str(include_str!("../../../public/sample-banks/common-knowledge.json")).unwrap()
    }

    #[test]
    fn sample_banks_are_valid() {
        for text in [
            include_str!("../../../public/sample-banks/common-knowledge.json"),
            include_str!("../../../public/sample-banks/jlpt-n5.json"),
            include_str!("../../../public/sample-banks/jlpt-n1.json"),
            include_str!("../../../public/sample-banks/nutrition-ch1.json"),
        ] {
            let r = validate(&serde_json::from_str(text).unwrap());
            assert!(r.errors.is_empty(), "{:?}", r.errors);
            assert!(r.bank.is_some());
        }
    }

    #[test]
    fn missing_option_count_is_an_error() {
        let mut b = sample();
        b.as_object_mut().unwrap().remove("optionCount");
        let r = validate(&b);
        assert!(r.errors.iter().any(|e| e.path.ends_with(".optionCount")));
    }

    #[test]
    fn option_count_must_match_without_pool() {
        let b = json!({"title": "t", "optionCount": {"single": 4}, "knowledgePoints": [
            {"id": "K1", "title": "a", "variants": [{"id": "V1", "type": "single", "question": "q",
              "options": [{"key":"A","text":"1"},{"key":"B","text":"2"},{"key":"C","text":"3"}], "answer": ["A"]}]},
            {"id": "K2", "title": "b", "variants": [{"id": "V2", "type": "calc", "question": "1+1=＿＿", "answer": [["2"]]}]}
        ]});
        let r = validate(&b);
        assert!(r.errors.iter().any(|e| e.msg.contains("要顯示 4 個選項")));
    }

    #[test]
    fn blanks_are_normalized_and_counted() {
        let b = json!({"title": "t", "knowledgePoints": [
            {"id": "K1", "title": "a", "variants": [{"id": "V1", "type": "fill", "question": "a___b", "answer": ["x"], "decoys": ["y"]}]},
            {"id": "K2", "title": "b", "variants": [{"id": "V2", "type": "calc", "question": "1+1=＿", "answer": [["2"]]}]}
        ]});
        let r = validate(&b);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let bank = r.bank.unwrap();
        assert_eq!(bank.knowledge_points[0].variants[0].question, "a＿＿b");
    }

    #[test]
    fn relation_weights_have_no_upper_bound() {
        let mut b = sample();
        b["relations"] = json!([{"a": "D-01", "b": "D-02", "weight": 250}, {"a": "D-02", "b": "D-01", "weight": 3}]);
        let r = validate(&b);
        assert!(r.errors.is_empty());
        assert_eq!(r.bank.unwrap().relations[0].weight, 250.0);
    }
}
