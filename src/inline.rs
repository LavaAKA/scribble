//! Live styling for plain text and Markdown: **bold**, _italic_, ~~strike~~, <u>underline</u>, `code`,
//! <span style="color:#rrggbb;font-size:20px">, # headings, > quotes, - bullets and ``` fences.
//! The marks stay in the text (drawn small and dim), so what you see is exactly what is saved.

use eframe::egui::{text::LayoutJob, Color32, FontFamily, FontId, Stroke, TextFormat};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub underline: bool,
    pub code: bool,
    pub dim: bool,
    pub color: Option<[u8; 3]>,
    pub size: Option<f32>,
    pub scale: f32,
    pub quote: bool,
    /// For dim (mark) runs: the byte range of the whole styled piece, so the mark can show while the caret is in it.
    pub pair: (usize, usize),
}

impl Default for Style {
    fn default() -> Self {
        Self { bold: false, italic: false, strike: false, underline: false, code: false, dim: false, color: None, size: None, scale: 1.0, quote: false, pair: (0, 0) }
    }
}

type Run = (usize, usize, Style);

fn push(out: &mut Vec<Run>, a: usize, b: usize, st: Style) {
    if a >= b {
        return;
    }
    match out.last_mut() {
        Some(l) if l.2 == st && l.1 == a => l.1 = b,
        _ => out.push((a, b, st)),
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

enum Mark {
    Bold,
    Strike,
    Underline,
    Italic,
    Code,
    Span(Option<[u8; 3]>, Option<f32>),
}

struct Pair {
    open: usize,
    inner_end: usize,
    close: usize,
    mark: Mark,
}

/// A balanced pair of marks opening at `i`, closing before `end`. Never crosses a blank line.
fn pair_at(t: &str, i: usize, end: usize) -> Option<Pair> {
    let rest = &t[i..end];
    let para = rest.find("\n\n").map_or(end, |p| i + p);
    let line = rest.find('\n').map_or(end, |p| i + p);
    let simple = |open: &str, close: &str, mark: Mark, limit: usize| -> Option<Pair> {
        let from = i + open.len();
        let j = t.get(from..limit)?.find(close)?;
        (j > 0).then_some(Pair { open: open.len(), inner_end: from + j, close: close.len(), mark })
    };
    if rest.starts_with("**") {
        simple("**", "**", Mark::Bold, para)
    } else if rest.starts_with("~~") {
        simple("~~", "~~", Mark::Strike, para)
    } else if rest.starts_with("<u>") {
        simple("<u>", "</u>", Mark::Underline, para)
    } else if rest.starts_with('`') {
        simple("`", "`", Mark::Code, line)
    } else if rest.starts_with("<span style=\"") {
        span_at(t, i, para)
    } else if rest.starts_with('_') {
        italic_at(t, i, para)
    } else {
        None
    }
}

fn span_at(t: &str, i: usize, limit: usize) -> Option<Pair> {
    let head = t.get(i..limit)?;
    let tag_end = head.find("\">")?;
    if tag_end < 13 {
        return None;
    }
    let (mut color, mut size) = (None, None);
    for prop in head[13..tag_end].split(';') {
        let prop = prop.trim();
        if let Some(hex) = prop.strip_prefix("color:#").filter(|h| h.len() == 6) {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                color = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
            }
        } else if let Some(px) = prop.strip_prefix("font-size:").and_then(|v| v.strip_suffix("px")) {
            size = px.trim().parse::<f32>().ok().filter(|s| (4.0..=200.0).contains(s));
        }
    }
    if color.is_none() && size.is_none() {
        return None;
    }
    let open = tag_end + 2;
    let (mut depth, mut k) = (1, i + open);
    loop {
        let rest = t.get(k..limit)?;
        let close = rest.find("</span>")?;
        match rest.find("<span") {
            Some(o) if o < close => {
                depth += 1;
                k += o + 5;
            }
            _ => {
                depth -= 1;
                if depth == 0 {
                    return Some(Pair { open, inner_end: k + close, close: 7, mark: Mark::Span(color, size) });
                }
                k += close + 7;
            }
        }
    }
}

/// `_x_` is italic only at word edges, so snake_case_names are left alone.
fn italic_at(t: &str, i: usize, limit: usize) -> Option<Pair> {
    if t[..i].chars().next_back().is_some_and(is_word) {
        return None;
    }
    let after = t.get(i + 1..limit)?;
    let first = after.chars().next()?;
    if first.is_whitespace() || first == '_' {
        return None;
    }
    for (off, ch) in after.char_indices() {
        if ch == '_' && off > 0 {
            let before = after[..off].chars().next_back()?;
            let next = after[off + 1..].chars().next();
            if !before.is_whitespace() && !next.is_some_and(is_word) {
                return Some(Pair { open: 1, inner_end: i + 1 + off, close: 1, mark: Mark::Italic });
            }
        }
    }
    None
}

fn scan(t: &str, from: usize, end: usize, st: Style, out: &mut Vec<Run>) {
    let (mut i, mut start) = (from, from);
    while i < end {
        let c = t[i..].chars().next().unwrap();
        if matches!(c, '*' | '~' | '<' | '`' | '_') {
            if let Some(p) = pair_at(t, i, end) {
                push(out, start, i, st);
                let dim = Style { dim: true, pair: (i, p.inner_end + p.close), ..st };
                push(out, i, i + p.open, dim);
                let inner = i + p.open;
                match p.mark {
                    Mark::Code => push(out, inner, p.inner_end, Style { code: true, ..st }),
                    m => {
                        let mut s2 = st;
                        match m {
                            Mark::Bold => s2.bold = true,
                            Mark::Italic => s2.italic = true,
                            Mark::Strike => s2.strike = true,
                            Mark::Underline => s2.underline = true,
                            Mark::Span(col, size) => {
                                s2.color = col.or(s2.color);
                                s2.size = size.or(s2.size);
                            }
                            Mark::Code => {}
                        }
                        scan(t, inner, p.inner_end, s2, out);
                    }
                }
                push(out, p.inner_end, p.inner_end + p.close, dim);
                i = p.inner_end + p.close;
                start = i;
                continue;
            }
        }
        i += c.len_utf8();
    }
    push(out, start, end, st);
}

/// (heading scale, is quote, bullet?, bytes of marker like "## ")
fn line_info(line: &str) -> (f32, bool, bool, usize) {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return ([1.6, 1.4, 1.25, 1.15, 1.1, 1.05][hashes - 1], false, false, hashes + 1);
    }
    if line.starts_with("> ") {
        return (1.0, true, false, 2);
    }
    if line.starts_with("- ") || line.starts_with("* ") {
        return (1.0, false, true, 2);
    }
    (1.0, false, false, 0)
}

/// Contiguous (start, end, style) runs that cover `text` exactly.
pub fn runs(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let (mut pos, mut chunk, mut fence) = (0, 0, false);
    let code = Style { code: true, ..Style::default() };
    for line in text.split_inclusive('\n') {
        let (a, b) = (pos, pos + line.len());
        pos = b;
        let is_fence = line.trim_start().starts_with("```");
        match (fence, is_fence) {
            (false, true) => {
                scan(text, chunk, a, Style::default(), &mut out);
                push(&mut out, a, b, Style { dim: true, pair: (a, b), ..code });
                fence = true;
            }
            (true, true) => {
                push(&mut out, a, b, Style { dim: true, pair: (a, b), ..code });
                fence = false;
                chunk = b;
            }
            (true, false) => push(&mut out, a, b, code),
            (false, false) => {}
        }
    }
    if !fence {
        scan(text, chunk, text.len(), Style::default(), &mut out);
    }
    apply_lines(text, out)
}

/// Heading / quote / bullet styling, which belongs to a whole line rather than to marks.
fn apply_lines(text: &str, runs: Vec<Run>) -> Vec<Run> {
    let mut out = Vec::with_capacity(runs.len());
    let mut cache: Option<(usize, (f32, bool, bool, usize))> = None;
    for (ra, rb, st) in runs {
        let mut a = ra;
        while a < rb {
            let ls = text[..a].rfind('\n').map_or(0, |p| p + 1);
            let le = text[ls..].find('\n').map_or(text.len(), |p| ls + p);
            let info = match cache {
                Some((s, i)) if s == ls => i,
                _ => {
                    let i = if st.code { (1.0, false, false, 0) } else { line_info(&text[ls..le]) };
                    cache = Some((ls, i));
                    i
                }
            };
            let b = rb.min(le + 1).min(text.len());
            let (scale, quote, bullet, plen) = info;
            let marker_end = ls + plen;
            if a < marker_end && !st.code {
                let m = b.min(marker_end);
                let marker = if bullet { Style { color: Some([120, 170, 240]), ..st } } else { Style { dim: true, pair: (ls, le), ..st } };
                push(&mut out, a, m, marker);
                a = m;
                if a >= b {
                    continue;
                }
            }
            push(&mut out, a, b, Style { scale: st.scale * scale, quote: st.quote || quote, ..st });
            a = b;
        }
    }
    out
}

pub fn layout_inline(text: &str, base: &FontId, bold: &FontFamily, spacing: f32, wrap: f32, plain: Color32, reveal: (usize, usize)) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    for (a, b, st) in runs(text) {
        let size = st.size.unwrap_or(base.size) * st.scale;
        let family = if st.code {
            FontFamily::Monospace
        } else if st.bold || st.scale > 1.0 {
            bold.clone()
        } else {
            base.family.clone()
        };
        let mut color = st.color.map_or(plain, |[r, g, b]| Color32::from_rgb(r, g, b));
        if st.quote {
            color = color.gamma_multiply(0.75);
        }
        let draw = if st.dim {
            // marks are invisible unless the caret or selection touches the styled piece
            if reveal.0 <= st.pair.1 && reveal.1 >= st.pair.0 {
                color = color.gamma_multiply(0.35);
                size * 0.7
            } else {
                color = Color32::TRANSPARENT;
                1.0
            }
        } else {
            size
        };
        let line = |on: bool| if on { Stroke::new(1.0, color) } else { Stroke::NONE };
        job.append(
            &text[a..b],
            0.0,
            TextFormat {
                font_id: FontId::new(draw, family),
                line_height: Some(size * spacing),
                color,
                italics: st.italic || st.quote,
                underline: line(st.underline),
                strikethrough: line(st.strike),
                background: if st.code { Color32::from_rgba_unmultiplied(128, 128, 128, 45) } else { Color32::TRANSPARENT },
                ..Default::default()
            },
        );
    }
    if job.sections.is_empty() {
        job.append("", 0.0, TextFormat { font_id: base.clone(), color: plain, line_height: Some(base.size * spacing), ..Default::default() });
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style_of(text: &str, needle: &str) -> Style {
        let at = text.find(needle).unwrap();
        runs(text).into_iter().find(|(a, b, _)| *a <= at && at < *b).unwrap().2
    }

    #[test]
    fn runs_always_cover_the_text_exactly() {
        let samples = [
            "", "plain", "**a** _b_ ~~c~~ <u>d</u> `e`", "**unbalanced", "_snake_case_name_ and __init__", "héllo **wörld** ✓\n\n_x_",
            "# Title\n> quote\n- item\n```\n**code**\n```\nafter", "<span style=\"color:#ff0000\">r</span>", "<span style=\"color:#zz\">x</span>",
            "<span style=\"color:#00ff00\"><span style=\"font-size:20px\">n</span></span>", "```\nunclosed fence **x**", "**", "****", "_", "<u>", "`",
            "<span style=\"", "<span style=\">", "line one **bold\nstill bold** done",
        ];
        for t in samples {
            let r = runs(t);
            let mut at = 0;
            for (a, b, _) in &r {
                assert_eq!(*a, at, "gap in {t:?}");
                assert!(b > a);
                at = *b;
            }
            assert_eq!(at, t.len(), "{t:?}");
        }
    }

    #[test]
    fn marks_style_their_contents_and_dim_themselves() {
        let t = "a **b** _c_ ~~d~~ <u>e</u> `f`";
        assert!(style_of(t, "b").bold && !style_of(t, "a").bold);
        assert!(style_of(t, "c").italic);
        assert!(style_of(t, "d").strike);
        assert!(style_of(t, "e").underline);
        assert!(style_of(t, "f").code);
        assert!(style_of(t, "**b").dim);
    }

    #[test]
    fn unbalanced_and_identifier_marks_are_left_alone() {
        assert!(!style_of("**a", "a").bold);
        assert!(runs("snake_case_name").iter().all(|r| !r.2.italic));
        assert!(runs("__init__ = 1").iter().all(|r| !r.2.italic));
        assert!(!style_of("```\n**x**\n```", "x").bold);
        assert!(style_of("line **bold\nstill** x", "still").bold); // spans may cross a line break
        assert!(!style_of("**a\n\nb**", "b").bold); // but not a blank line
    }

    #[test]
    fn spans_set_color_and_size_and_nest() {
        let t = "<span style=\"color:#ff8000\">AA <span style=\"font-size:24px\">BB</span></span> CC";
        assert_eq!(style_of(t, "AA").color, Some([255, 128, 0]));
        let inner = style_of(t, "BB");
        assert_eq!((inner.color, inner.size), (Some([255, 128, 0]), Some(24.0)));
        assert_eq!(style_of(t, "CC").color, None);
        assert_eq!(style_of("<span style=\"color:#zz\">q</span>", "q").color, None);
    }

    #[test]
    fn lines_get_heading_quote_and_bullet_styles() {
        let t = "# Big\nplain\n> said\n- item";
        assert!(style_of(t, "Big").scale > 1.0);
        assert!(style_of(t, "# ").dim);
        assert_eq!(style_of(t, "plain").scale, 1.0);
        assert!(style_of(t, "said").quote);
        assert!(style_of(t, "- ").color.is_some());
        assert_eq!(style_of("#tag", "tag").scale, 1.0);
    }
}
