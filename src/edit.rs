//! Pure text transforms. Selections are (start, end) in *char* indices, start <= end.

pub struct Edit {
    pub text: String,
    pub sel: (usize, usize),
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// Char index where each line starts.
fn starts(lines: &[&str]) -> Vec<usize> {
    let mut s = Vec::with_capacity(lines.len());
    let mut n = 0;
    for l in lines {
        s.push(n);
        n += l.chars().count() + 1;
    }
    s
}

/// First and last line touched by the selection (a selection ending at column 0 excludes that line).
fn span(lines: &[&str], sel: (usize, usize)) -> (usize, usize) {
    let st = starts(lines);
    let line_of = |i: usize| st.partition_point(|&s| s <= i).saturating_sub(1);
    let a = line_of(sel.0);
    let mut b = line_of(sel.1);
    if sel.1 > sel.0 && st[b] == sel.1 && b > a {
        b -= 1;
    }
    (a, b)
}

/// Rewrite lines a..=b with `f`, selecting the new block (or keeping the caret for a caret-only edit).
fn replace_block(text: &str, sel: (usize, usize), f: impl Fn(&str) -> String) -> Edit {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let block_start = starts(&lines)[a];
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    let old_len: usize = out[a..=b].iter().map(|l| l.chars().count()).sum();
    for l in &mut out[a..=b] {
        *l = f(l);
    }
    let new_len: usize = out[a..=b].iter().map(|l| l.chars().count()).sum();
    let new_sel = if sel.0 == sel.1 {
        let c = (sel.0 as isize + new_len as isize - old_len as isize)
            .clamp(block_start as isize, (block_start + new_len) as isize) as usize;
        (c, c)
    } else {
        (block_start, block_start + new_len + (b - a))
    };
    Edit { text: out.join("\n"), sel: new_sel }
}

pub fn indent(text: &str, sel: (usize, usize), unit: &str) -> Edit {
    replace_block(text, sel, |l| if l.is_empty() { String::new() } else { format!("{unit}{l}") })
}

pub fn unindent(text: &str, sel: (usize, usize), width: usize) -> Edit {
    replace_block(text, sel, |l| {
        if let Some(r) = l.strip_prefix('\t') {
            return r.to_string();
        }
        let n = l.chars().take(width).take_while(|c| *c == ' ').count();
        l.chars().skip(n).collect()
    })
}

pub fn toggle_comment(text: &str, sel: (usize, usize), prefix: &str) -> Edit {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let live = || lines[a..=b].iter().filter(|l| !l.trim().is_empty());
    let all = live().all(|l| l.trim_start().starts_with(prefix));
    let min_indent = live().map(|l| l.chars().take_while(|c| c.is_whitespace()).count()).min().unwrap_or(0);
    replace_block(text, sel, |l| {
        if l.trim().is_empty() {
            return l.to_string();
        }
        if all {
            let ind: String = l.chars().take_while(|c| c.is_whitespace()).collect();
            let rest = l.trim_start().strip_prefix(prefix).unwrap_or(l);
            format!("{ind}{}", rest.strip_prefix(' ').unwrap_or(rest))
        } else {
            let head: String = l.chars().take(min_indent).collect();
            let tail: String = l.chars().skip(min_indent).collect();
            format!("{head}{prefix} {tail}")
        }
    })
}

/// Wrap the selection in `open`/`close` (Markdown marks), or take them off if they are already there.
/// With no selection it inserts the pair and leaves the caret between.
pub fn toggle_wrap(text: &str, sel: (usize, usize), open: &str, close: &str) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    let (ol, cl) = (open.chars().count(), close.chars().count());
    let s = |from: usize, to: usize| -> String { chars[from..to.min(chars.len())].iter().collect() };
    let build = |parts: [&str; 3]| parts.concat();
    // marks just outside the selection
    if a >= ol && b + cl <= chars.len() && s(a - ol, a) == open && s(b, b + cl) == close {
        return Edit { text: build([&s(0, a - ol), &s(a, b), &s(b + cl, chars.len())]), sel: (a - ol, b - ol) };
    }
    // marks inside the selection
    if b - a >= ol + cl && s(a, a + ol) == open && s(b - cl, b) == close {
        return Edit { text: build([&s(0, a), &s(a + ol, b - cl), &s(b, chars.len())]), sel: (a, b - ol - cl) };
    }
    Edit { text: build([&s(0, a), &format!("{open}{}{close}", s(a, b)), &s(b, chars.len())]), sel: (a + ol, b + ol) }
}

/// Set (`Some`) or remove (`None`) one inline style property, e.g. `color` or `font-size`, on the selection by
/// wrapping it in `<span style="prop:value">`. An existing wrapper for the same property is replaced, not nested.
pub fn set_span(text: &str, sel: (usize, usize), prop: &str, value: Option<&str>) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    if a == b {
        return Edit { text: text.to_string(), sel };
    }
    let (before, mid, after): (String, String, String) = (chars[..a].iter().collect(), chars[a..b].iter().collect(), chars[b..].iter().collect());
    let key = format!("<span style=\"{prop}:");
    let close = "</span>";
    let opener = value.map(|v| format!("<span style=\"{prop}:{v}\">"));
    // a wrapper for this property sits right outside the selection
    if let Some(p) = before.rfind(&key) {
        let old = &before[p..];
        if old.ends_with("\">") && old.matches('<').count() == 1 && after.starts_with(close) {
            let old_len = old.chars().count();
            return match opener {
                Some(o) => {
                    let shift = o.chars().count() as isize - old_len as isize;
                    let sel = ((a as isize + shift) as usize, (b as isize + shift) as usize);
                    Edit { text: format!("{}{o}{mid}{after}", &before[..p]), sel }
                }
                None => Edit { text: format!("{}{mid}{}", &before[..p], &after[close.len()..]), sel: (a - old_len, b - old_len) },
            };
        }
    }
    match opener {
        None => Edit { text: text.to_string(), sel },
        Some(o) => {
            let ol = o.chars().count();
            Edit { text: format!("{before}{o}{mid}{close}{after}"), sel: (a + ol, b + ol) }
        }
    }
}

/// Add `prefix` (e.g. "- " or "> ") to the selected lines, or remove it if they all have it.
pub fn toggle_prefix(text: &str, sel: (usize, usize), prefix: &str) -> Edit {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let all = lines[a..=b].iter().filter(|l| !l.trim().is_empty()).all(|l| l.starts_with(prefix));
    replace_block(text, sel, |l| {
        if l.trim().is_empty() {
            l.to_string()
        } else if all {
            l.strip_prefix(prefix).unwrap_or(l).to_string()
        } else if l.starts_with(prefix) {
            l.to_string()
        } else {
            format!("{prefix}{l}")
        }
    })
}

fn strip_line_style(l: &str) -> &str {
    let t = l.trim_start_matches('#');
    if t.len() != l.len() && l.len() - t.len() <= 6 && t.starts_with(' ') {
        return &t[1..];
    }
    l.strip_prefix("> ").unwrap_or(l)
}

/// Make the selected lines a heading / quote / plain paragraph. `prefix` is "# ", "## ", "> " or "".
pub fn set_line_style(text: &str, sel: (usize, usize), prefix: &str) -> Edit {
    replace_block(text, sel, |l| if l.trim().is_empty() { l.to_string() } else { format!("{prefix}{}", strip_line_style(l)) })
}

/// Remove Markdown marks: bold, italic, strike, code, underline tags, and heading/quote/list prefixes.
pub fn clear_styles_text(s: &str) -> String {
    let mut out = s.to_string();
    for mark in ["**", "~~", "<u>", "</u>", "`"] {
        out = out.replace(mark, "");
    }
    let span = regex::Regex::new(r#"<span style="[^"]*">|</span>"#).unwrap();
    out = span.replace_all(&out, "").into_owned();
    let italic = regex::Regex::new(r"(^|[^\w])_([^_\n]+)_([^\w]|$)").unwrap();
    out = italic.replace_all(&out, "$1$2$3").into_owned();
    out.split('\n')
        .map(|l| {
            let t = strip_line_style(l);
            t.strip_prefix("- ").unwrap_or(t)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Clear styles on the selection, or on the current line when nothing is selected.
pub fn clear_styles(text: &str, sel: (usize, usize)) -> Edit {
    if sel.0 == sel.1 {
        replace_block(text, sel, clear_styles_text)
    } else {
        on_selection_or_all(text, sel, clear_styles_text)
    }
}

pub fn duplicate_lines(text: &str, sel: (usize, usize)) -> Edit {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let block = &lines[a..=b];
    let block_len: usize = block.iter().map(|l| l.chars().count() + 1).sum();
    let mut out: Vec<&str> = lines[..=b].to_vec();
    out.extend(block);
    out.extend(&lines[b + 1..]);
    Edit { text: out.join("\n"), sel: (sel.0 + block_len, sel.1 + block_len) }
}

pub fn delete_lines(text: &str, sel: (usize, usize)) -> Edit {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let at = starts(&lines)[a];
    let mut out: Vec<&str> = lines[..a].to_vec();
    out.extend(&lines[b + 1..]);
    let text = out.join("\n");
    let caret = at.min(text.chars().count());
    Edit { text, sel: (caret, caret) }
}

/// Move the selected lines up (`up = true`) or down. None if already at the edge.
pub fn move_lines(text: &str, sel: (usize, usize), up: bool) -> Option<Edit> {
    let lines = lines_of(text);
    let (a, b) = span(&lines, sel);
    let mut out: Vec<&str> = lines.clone();
    let shift: isize = if up {
        if a == 0 {
            return None;
        }
        let moved = out.remove(a - 1);
        out.insert(b, moved);
        -(lines[a - 1].chars().count() as isize + 1)
    } else {
        if b + 1 >= lines.len() {
            return None;
        }
        let moved = out.remove(b + 1);
        out.insert(a, moved);
        lines[b + 1].chars().count() as isize + 1
    };
    let mv = |i: usize| (i as isize + shift) as usize;
    Some(Edit { text: out.join("\n"), sel: (mv(sel.0), mv(sel.1)) })
}

pub fn trim_trailing(text: &str) -> String {
    text.split('\n').map(|l| l.trim_end_matches([' ', '\t'])).collect::<Vec<_>>().join("\n")
}

/// Apply `f` to the selected text, or to the whole document when nothing is selected.
pub fn on_selection_or_all(text: &str, sel: (usize, usize), f: impl Fn(&str) -> String) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = if sel.0 == sel.1 { (0, chars.len()) } else { (sel.0.min(chars.len()), sel.1.min(chars.len())) };
    let head: String = chars[..a].iter().collect();
    let mid: String = chars[a..b].iter().collect();
    let tail: String = chars[b..].iter().collect();
    let new_mid = f(&mid);
    let end = a + new_mid.chars().count();
    Edit { text: format!("{head}{new_mid}{tail}"), sel: (a, end) }
}

pub fn sort_lines(s: &str) -> String {
    let mut v: Vec<&str> = s.split('\n').collect();
    v.sort_by_key(|l| l.to_lowercase());
    v.join("\n")
}

pub fn dedupe_lines(s: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    s.split('\n').filter(|l| seen.insert(*l)).collect::<Vec<_>>().join("\n")
}

pub fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if c.is_alphabetic() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = !(c == '\'' || c == '_');
        }
    }
    out
}

/// Leading whitespace of the line the char index `at` sits on, and the char just before `at`.
pub fn indent_at(text: &str, at: usize) -> (String, Option<char>) {
    let before: String = text.chars().take(at).collect();
    let line = before.rsplit('\n').next().unwrap_or("");
    (line.chars().take_while(|c| *c == ' ' || *c == '\t').collect(), before.chars().last())
}

/// 0-based (line, column) for a char index.
pub fn line_col(text: &str, at: usize) -> (usize, usize) {
    let (mut line, mut col) = (0, 0);
    for c in text.chars().take(at) {
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Char index of the start of 0-based `line`, clamped to the last line.
pub fn line_start(text: &str, line: usize) -> usize {
    let mut n = 0;
    let mut last = 0;
    for (i, l) in text.split('\n').enumerate() {
        last = n;
        if i == line {
            return n;
        }
        n += l.chars().count() + 1;
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_toggles_both_ways() {
        let e = toggle_comment("a\n  b", (0, 5), "//");
        assert_eq!(e.text, "// a\n//   b");
        assert_eq!(toggle_comment(&e.text, e.sel, "//").text, "a\n  b");
    }

    #[test]
    fn indent_unindent_roundtrip() {
        let e = indent("a\n\nb", (0, 4), "    ");
        assert_eq!(e.text, "    a\n\n    b");
        assert_eq!(unindent(&e.text, e.sel, 4).text, "a\n\nb");
    }

    #[test]
    fn selection_ending_at_column_zero_skips_that_line() {
        assert_eq!(indent("a\nb", (0, 2), "  ").text, "  a\nb");
    }

    #[test]
    fn duplicate_delete_move() {
        let d = duplicate_lines("a\nb", (0, 0));
        assert_eq!(d.text, "a\na\nb");
        assert_eq!(d.sel, (2, 2));
        assert_eq!(delete_lines("a\nb\nc", (2, 2)).text, "a\nc");
        assert_eq!(delete_lines("only", (0, 0)).text, "");
        let m = move_lines("a\nb\nc", (2, 2), true).unwrap();
        assert_eq!((m.text.as_str(), m.sel), ("b\na\nc", (0, 0)));
        let m = move_lines("a\nb\nc", (0, 0), false).unwrap();
        assert_eq!((m.text.as_str(), m.sel), ("b\na\nc", (2, 2)));
        assert!(move_lines("a\nb", (0, 0), true).is_none());
        assert!(move_lines("a\nb", (2, 2), false).is_none());
    }

    #[test]
    fn text_tools() {
        assert_eq!(trim_trailing("a  \n\tb\t"), "a\n\tb");
        assert_eq!(sort_lines("b\nA\nc"), "A\nb\nc");
        assert_eq!(dedupe_lines("a\nb\na"), "a\nb");
        assert_eq!(title_case("hello wORLD it's"), "Hello World It's");
        let e = on_selection_or_all("ab cd", (3, 5), |s| s.to_uppercase());
        assert_eq!((e.text.as_str(), e.sel), ("ab CD", (3, 5)));
        assert_eq!(on_selection_or_all("ab", (1, 1), |s| s.to_uppercase()).text, "AB");
    }

    #[test]
    fn wrap_toggles_and_unwraps() {
        let e = toggle_wrap("say hi now", (4, 6), "**", "**");
        assert_eq!((e.text.as_str(), e.sel), ("say **hi** now", (6, 8)));
        let back = toggle_wrap(&e.text, e.sel, "**", "**"); // marks outside the selection
        assert_eq!((back.text.as_str(), back.sel), ("say hi now", (4, 6)));
        let inner = toggle_wrap("a **hi** b", (2, 8), "**", "**"); // marks inside the selection
        assert_eq!((inner.text.as_str(), inner.sel), ("a hi b", (2, 4)));
        let empty = toggle_wrap("ab", (1, 1), "`", "`");
        assert_eq!((empty.text.as_str(), empty.sel), ("a``b", (2, 2)));
        assert_eq!(toggle_wrap("é ü", (0, 1), "_", "_").text, "_é_ ü");
        // italic uses `_`, so it can't mistake the stars of a bold selection for its own marks
        assert_eq!(toggle_wrap("**x**", (2, 3), "_", "_").text, "**_x_**");
    }

    #[test]
    fn span_sets_replaces_and_removes() {
        let wrapped = set_span("say hi now", (4, 6), "color", Some("#ff0000"));
        assert_eq!(wrapped.text, "say <span style=\"color:#ff0000\">hi</span> now");
        assert_eq!(&wrapped.text.chars().skip(wrapped.sel.0).take(2).collect::<String>(), "hi");
        let recolored = set_span(&wrapped.text, wrapped.sel, "color", Some("#00ff00"));
        assert_eq!(recolored.text, "say <span style=\"color:#00ff00\">hi</span> now");
        assert_eq!(&recolored.text.chars().skip(recolored.sel.0).take(2).collect::<String>(), "hi");
        let cleared = set_span(&recolored.text, recolored.sel, "color", None);
        assert_eq!((cleared.text.as_str(), cleared.sel), ("say hi now", (4, 6)));
        // a different property nests instead of replacing
        let both = set_span(&wrapped.text, wrapped.sel, "font-size", Some("24px"));
        assert!(both.text.contains("font-size:24px\"><") || both.text.contains("font-size:24px\">hi"));
        assert!(both.text.matches("</span>").count() == 2);
        // nothing to remove, or nothing selected: unchanged
        assert_eq!(set_span("plain", (0, 5), "color", None).text, "plain");
        assert_eq!(set_span("plain", (2, 2), "color", Some("#fff")).text, "plain");
        assert_eq!(set_span("é ü", (0, 1), "color", Some("#111111")).text, "<span style=\"color:#111111\">é</span> ü");
    }

    #[test]
    fn prefix_and_line_styles() {
        assert_eq!(toggle_prefix("a\n\nb", (0, 4), "- ").text, "- a\n\n- b");
        assert_eq!(toggle_prefix("- a\n- b", (0, 7), "- ").text, "a\nb");
        assert_eq!(toggle_prefix("- a\nb", (0, 5), "- ").text, "- a\n- b"); // mixed: fills in the gaps
        assert_eq!(set_line_style("# Title", (0, 0), "## ").text, "## Title");
        assert_eq!(set_line_style("> quote", (0, 0), "").text, "quote");
        assert_eq!(set_line_style("plain", (0, 0), "# ").text, "# plain");
        assert_eq!(set_line_style("#hashtag", (0, 0), "# ").text, "# #hashtag"); // no space: not a heading
    }

    #[test]
    fn clear_styles_strips_marks_only() {
        assert_eq!(clear_styles_text("## **Bold** _it_ ~~x~~ `c` <u>u</u>"), "Bold it x c u");
        assert_eq!(clear_styles_text("snake_case_name"), "snake_case_name"); // identifiers survive
        assert_eq!(clear_styles_text("> - item"), "item");
        let e = clear_styles("**a**\n**b**", (0, 0)); // no selection: current line only
        assert_eq!(e.text, "a\n**b**");
    }

    #[test]
    fn positions() {
        assert_eq!(line_col("ab\ncd", 4), (1, 1));
        assert_eq!(line_start("ab\ncd", 1), 3);
        assert_eq!(line_start("ab\ncd", 9), 3);
        assert_eq!(indent_at("  foo{", 6), ("  ".into(), Some('{')));
    }
}
