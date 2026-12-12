//! Find/replace matching. Literal searches reuse the regex engine (escaped), so both modes share one path.

use regex::{Regex, RegexBuilder};

pub fn build(query: &str, case: bool, regex: bool, word: bool) -> Result<Regex, String> {
    let mut pat = if regex { query.to_string() } else { regex::escape(query) };
    if word {
        // "half" boundaries also work when the query starts or ends with punctuation
        pat = format!(r"\b{{start-half}}(?:{pat})\b{{end-half}}");
    }
    RegexBuilder::new(&pat).case_insensitive(!case).build().map_err(|e| e.to_string())
}

/// Non-empty matches as (start, end) *char* ranges, capped so a pathological query can't flood the UI.
pub fn find_all(text: &str, re: &Regex) -> Vec<(usize, usize)> {
    let (mut byte, mut chars) = (0, 0);
    let mut out = Vec::new();
    for m in re.find_iter(text) {
        if m.is_empty() {
            continue;
        }
        chars += text[byte..m.start()].chars().count();
        let start = chars;
        chars += m.as_str().chars().count();
        byte = m.end();
        out.push((start, chars));
        if out.len() >= 20_000 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_case_and_regex_modes() {
        let t = "Foo foo.bar é foo";
        assert_eq!(find_all(t, &build("foo", false, false, false).unwrap()), [(0, 3), (4, 7), (14, 17)]);
        assert_eq!(find_all(t, &build("foo", true, false, false).unwrap()), [(4, 7), (14, 17)]);
        let t2 = "foo.bar fooxbar é";
        assert_eq!(find_all(t2, &build("o.b", true, false, false).unwrap()), [(2, 5)]); // '.' is literal
        assert_eq!(find_all(t2, &build("o.b", true, true, false).unwrap()), [(2, 5), (10, 13)]);
        assert_eq!(find_all(t2, &build("é", true, false, false).unwrap()), [(16, 17)]); // char, not byte, indices
        assert_eq!(find_all("cat concat cat_x cat.", &build("cat", true, false, true).unwrap()), [(0, 3), (17, 20)]);
        assert_eq!(find_all("a (x) b", &build("(x)", true, false, true).unwrap()), [(2, 5)]);
        assert!(build("(", true, true, false).is_err());
        assert!(find_all("abc", &build("x*", true, true, false).unwrap()).is_empty());
    }
}
