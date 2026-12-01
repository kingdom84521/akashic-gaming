//! 題目、選項、解析、文章通用的文字標記。
//!
//! - 換行 → 換行
//! - 「> 」開頭的行 → 引文區塊（題幹、例句）
//! - `[[文字]]` → 底線
//! - `**文字**` → 粗體
//! - `{漢字|かんじ}` → 注音（讀音顯示在字的上方）
//! - `![說明](img:代號)` → 圖片

#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String),
    Underline(Vec<Inline>),
    Bold(Vec<Inline>),
    Ruby { base: String, reading: String },
    Image { alt: String, src: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// 一般的一行
    Line(Vec<Inline>),
    /// 連續「> 」開頭的行，合成一個引文區塊
    Quote(Vec<Vec<Inline>>),
}

fn quote_rest(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let rest = t.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

pub fn parse(text: &str) -> Vec<Block> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    let mut quote: Vec<Vec<Inline>> = Vec::new();
    for line in normalized.split('\n') {
        match quote_rest(line) {
            Some(rest) => quote.push(parse_inline(rest)),
            None => {
                if !quote.is_empty() {
                    out.push(Block::Quote(std::mem::take(&mut quote)));
                }
                out.push(Block::Line(parse_inline(line)));
            }
        }
    }
    if !quote.is_empty() {
        out.push(Block::Quote(quote));
    }
    out
}

/// `![說明](來源)`：回傳 (說明, 來源, 整段的長度)
fn match_image(s: &str) -> Option<(String, String, usize)> {
    let rest = s.strip_prefix("![")?;
    let close = rest.find(']')?;
    let alt = &rest[..close];
    let after = rest[close + 1..].strip_prefix('(')?;
    let end = after.find(')')?;
    let src = &after[..end];
    if src.is_empty() || src.chars().any(char::is_whitespace) {
        return None;
    }
    Some((alt.to_string(), src.to_string(), 2 + close + 1 + 1 + end + 1))
}

fn match_pair<'a>(s: &'a str, open: &str, close: &str) -> Option<(&'a str, usize)> {
    let rest = s.strip_prefix(open)?;
    let end = rest.find(close)?;
    if end == 0 {
        return None;
    }
    Some((&rest[..end], open.len() + end + close.len()))
}

fn match_ruby(s: &str) -> Option<(String, String, usize)> {
    let rest = s.strip_prefix('{')?;
    let end = rest.find('}')?;
    let body = &rest[..end];
    let (base, reading) = body.split_once('|')?;
    let bad = |t: &str| t.is_empty() || t.chars().any(|c| c.is_whitespace() || c == '{' || c == '|');
    if bad(base) || bad(reading) {
        return None;
    }
    Some((base.to_string(), reading.to_string(), 1 + end + 1))
}

pub fn parse_inline(s: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let flush = |text: &mut String, out: &mut Vec<Inline>| {
        if !text.is_empty() {
            out.push(Inline::Text(std::mem::take(text)));
        }
    };
    while i < s.len() {
        let rest = &s[i..];
        if let Some((alt, src, len)) = match_image(rest) {
            flush(&mut text, &mut out);
            out.push(Inline::Image { alt, src });
            i += len;
        } else if let Some((inner, len)) = match_pair(rest, "[[", "]]") {
            flush(&mut text, &mut out);
            out.push(Inline::Underline(parse_inline(inner)));
            i += len;
        } else if let Some((inner, len)) = match_pair(rest, "**", "**") {
            flush(&mut text, &mut out);
            out.push(Inline::Bold(parse_inline(inner)));
            i += len;
        } else if let Some((base, reading, len)) = match_ruby(rest) {
            flush(&mut text, &mut out);
            out.push(Inline::Ruby { base, reading });
            i += len;
        } else {
            let c = rest.chars().next().unwrap();
            text.push(c);
            i += c.len_utf8();
        }
    }
    flush(&mut text, &mut out);
    out
}

fn plain_inline(xs: &[Inline], out: &mut String) {
    for x in xs {
        match x {
            Inline::Text(t) => out.push_str(t),
            Inline::Underline(inner) | Inline::Bold(inner) => plain_inline(inner, out),
            Inline::Ruby { base, .. } => out.push_str(base),
            Inline::Image { alt, .. } => {
                out.push_str("［圖");
                if !alt.is_empty() {
                    out.push('：');
                    out.push_str(alt);
                }
                out.push('］');
            }
        }
    }
}

/// 去掉所有標記的純文字（比對答案、估難度、搜尋用）。換行變成空格
pub fn plain(text: &str) -> String {
    let mut parts = Vec::new();
    for b in parse(text) {
        match b {
            Block::Line(xs) => {
                let mut s = String::new();
                plain_inline(&xs, &mut s);
                parts.push(s);
            }
            Block::Quote(lines) => {
                for xs in lines {
                    let mut s = String::new();
                    plain_inline(&xs, &mut s);
                    parts.push(s);
                }
            }
        }
    }
    parts.join(" ")
}

/// 文字裡引用的所有圖片來源（img:代號 或 data URI）
pub fn image_refs(text: &str) -> Vec<String> {
    fn walk(xs: &[Inline], out: &mut Vec<String>) {
        for x in xs {
            match x {
                Inline::Image { src, .. } => out.push(src.clone()),
                Inline::Underline(i) | Inline::Bold(i) => walk(i, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for b in parse(text) {
        match b {
            Block::Line(xs) => walk(&xs, &mut out),
            Block::Quote(lines) => lines.iter().for_each(|xs| walk(xs, &mut out)),
        }
    }
    out
}

/// 合法的內嵌圖片：data:image/png（jpeg、gif、webp、svg+xml）;base64,...
pub fn is_data_image(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("data:image/") else { return false };
    let Some((kind, data)) = rest.split_once(";base64,") else { return false };
    matches!(kind, "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg+xml")
        && !data.is_empty()
        && data.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=') || c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_lines_become_one_block() {
        let b = parse("次の文の＿＿に入る言葉は？\n> 彼は[[携わる]]。\n> 二行目");
        assert_eq!(b.len(), 2);
        assert!(matches!(&b[1], Block::Quote(l) if l.len() == 2));
    }

    #[test]
    fn nested_marks_and_ruby() {
        let xs = parse_inline("**[[大切]]**な{漢字|かんじ}");
        assert_eq!(
            xs,
            vec![
                Inline::Bold(vec![Inline::Underline(vec![Inline::Text("大切".into())])]),
                Inline::Text("な".into()),
                Inline::Ruby { base: "漢字".into(), reading: "かんじ".into() },
            ]
        );
    }

    #[test]
    fn plain_strips_marks() {
        assert_eq!(plain("> {食|た}べ**ます**\n![圖說](img:a)"), "食べます ［圖：圖說］");
    }

    #[test]
    fn data_image_check() {
        assert!(is_data_image("data:image/png;base64,iVBORw0KGgo="));
        assert!(!is_data_image("https://example.com/a.png"));
    }
}
