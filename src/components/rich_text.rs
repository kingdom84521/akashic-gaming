//! 把題庫的文字標記（引文、底線、粗體、注音、圖片）顯示成畫面。

use crate::app::app_state;
use crate::models::question_bank::text_format::{parse, Block, Inline};
use crate::models::question_bank::{image_src, Passage};
use leptos::prelude::*;

fn text_with_blanks(t: &str, blanks: bool) -> AnyView {
    if !blanks || !t.contains("＿＿") {
        return t.to_string().into_any();
    }
    let parts: Vec<String> = t.split("＿＿").map(String::from).collect();
    let n = parts.len();
    parts
        .into_iter()
        .enumerate()
        .map(|(i, p)| view! { {p} {(i + 1 < n).then(|| view! { <u class="blank">"　　　"</u> })} })
        .collect_view()
        .into_any()
}

fn inline_view(x: Inline, img_class: &'static str, blanks: bool) -> AnyView {
    match x {
        Inline::Text(t) => text_with_blanks(&t, blanks),
        Inline::Underline(inner) => view! { <u class="ul">{inline_list(inner, img_class, blanks)}</u> }.into_any(),
        Inline::Bold(inner) => view! { <b>{inline_list(inner, img_class, blanks)}</b> }.into_any(),
        Inline::Ruby { base, reading } => view! { <ruby>{base}<rt>{reading}</rt></ruby> }.into_any(),
        Inline::Image { alt, src } => {
            let state = app_state();
            let url = state.bank.with_untracked(|b| b.as_ref().and_then(|b| image_src(b, &src).map(String::from)));
            match url {
                Some(u) => view! { <img class=format!("rimg {img_class}") src=u alt=alt draggable="false"/> }.into_any(),
                None => {
                    let label = if alt.is_empty() { src } else { alt };
                    view! { <span class="rimg-missing">{format!("［缺圖：{label}］")}</span> }.into_any()
                }
            }
        }
    }
}

fn inline_list(xs: Vec<Inline>, img_class: &'static str, blanks: bool) -> AnyView {
    xs.into_iter().map(|x| inline_view(x, img_class, blanks)).collect_view().into_any()
}

/// 有標記的文字。img_class：圖片要用的大小（qimg 題目、cimg 選項、timg 小圖）；blanks：把「＿＿」畫成空格底線
pub fn rich(text: &str, img_class: &'static str, blanks: bool) -> AnyView {
    let blocks = parse(text);
    let mut out: Vec<AnyView> = vec![];
    let mut prev_quote = true;
    for b in blocks {
        match b {
            Block::Quote(lines) => {
                let n = lines.len();
                out.push(
                    view! {
                        <span class="qstem">
                            {lines
                                .into_iter()
                                .enumerate()
                                .map(|(i, l)| view! { {inline_list(l, img_class, blanks)} {(i + 1 < n).then(|| view! { <br/> })} })
                                .collect_view()}
                        </span>
                    }
                    .into_any(),
                );
                prev_quote = true;
            }
            Block::Line(xs) => {
                // 引文區塊本身就是獨立一塊，前後不用再多一個換行
                if !prev_quote {
                    out.push(view! { <br/> }.into_any());
                }
                out.push(inline_list(xs, img_class, blanks));
                prev_quote = false;
            }
        }
    }
    out.collect_view().into_any()
}

#[component]
pub fn RichText(#[prop(into)] text: String, #[prop(default = "")] img: &'static str, #[prop(default = false)] blanks: bool) -> impl IntoView {
    rich(&text, img, blanks)
}

/// 閱讀題的文章：空一行分段
#[component]
pub fn PassageText(passage: Passage) -> impl IntoView {
    passage
        .text
        .split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| view! { <p>{rich(p.trim_matches('\n'), "", false)}</p> })
        .collect_view()
}

thread_local! {
    static BANK: std::cell::RefCell<Option<crate::models::question_bank::Bank>> = const { std::cell::RefCell::new(None) };
}

/// 戰鬥畫面在事件處理裡產生 HTML，拿不到 Leptos 的 context，所以題庫另外放一份在這裡（App 換題庫時更新）
pub fn set_bank(b: Option<crate::models::question_bank::Bank>) {
    BANK.with(|x| *x.borrow_mut() = b);
}

/// 跟 rich 一樣，但輸出 HTML 字串（戰鬥畫面用，直接放進 innerHTML）。文字都會跳脫
pub fn rich_html(text: &str, img_class: &str, blanks: bool) -> String {
    let bank = BANK.with(|b| b.borrow().clone());
    fn esc(t: &str) -> String {
        t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }
    fn inline(xs: &[Inline], img: &str, blanks: bool, bank: &Option<crate::models::question_bank::Bank>, out: &mut String) {
        for x in xs {
            match x {
                Inline::Text(t) => {
                    let e = esc(t);
                    out.push_str(&if blanks { e.replace("＿＿", r#"<u class="blank">　　　</u>"#) } else { e });
                }
                Inline::Underline(i) => {
                    out.push_str(r#"<u class="ul">"#);
                    inline(i, img, blanks, bank, out);
                    out.push_str("</u>");
                }
                Inline::Bold(i) => {
                    out.push_str("<b>");
                    inline(i, img, blanks, bank, out);
                    out.push_str("</b>");
                }
                Inline::Ruby { base, reading } => out.push_str(&format!("<ruby>{}<rt>{}</rt></ruby>", esc(base), esc(reading))),
                Inline::Image { alt, src } => match bank.as_ref().and_then(|b| image_src(b, src)) {
                    Some(u) => out.push_str(&format!(r#"<img class="rimg {img}" src="{}" alt="{}" draggable="false">"#, esc(u), esc(alt))),
                    None => out.push_str(&format!(r#"<span class="rimg-missing">［缺圖：{}］</span>"#, esc(if alt.is_empty() { src } else { alt }))),
                },
            }
        }
    }
    let mut out = String::new();
    let mut prev_quote = true;
    for b in parse(text) {
        match b {
            Block::Quote(lines) => {
                out.push_str(r#"<span class="qstem">"#);
                for (i, l) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push_str("<br>");
                    }
                    inline(l, img_class, blanks, &bank, &mut out);
                }
                out.push_str("</span>");
                prev_quote = true;
            }
            Block::Line(xs) => {
                if !prev_quote {
                    out.push_str("<br>");
                }
                inline(&xs, img_class, blanks, &bank, &mut out);
                prev_quote = false;
            }
        }
    }
    out
}

pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
