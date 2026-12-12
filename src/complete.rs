//! Word completion from the words already in your open files.

use std::collections::HashMap;

/// Common English words, most frequent first (google-10000-english, no-swears edition).
static DICT: &str = include_str!("../assets/words.txt");

/// Common English word pairs, used until you've written enough of your own.
const COMMON_PAIRS: &[(&str, &str)] = &[
    ("of", "the"), ("in", "the"), ("to", "be"), ("it", "is"), ("i", "am"), ("you", "are"), ("thank", "you"),
    ("how", "are"), ("do", "not"), ("a", "lot"), ("such", "as"), ("for", "the"), ("on", "the"), ("at", "the"),
    ("is", "a"), ("this", "is"), ("there", "is"), ("what", "is"), ("i", "have"), ("we", "are"), ("if", "you"),
    ("as", "a"), ("with", "the"), ("and", "the"), ("going", "to"), ("want", "to"), ("have", "to"), ("would", "be"),
    ("could", "be"), ("will", "be"), ("can", "be"), ("should", "be"), ("let", "me"), ("please", "let"),
    ("looking", "forward"), ("forward", "to"), ("kind", "of"), ("sort", "of"), ("a", "few"), ("in", "order"),
    ("order", "to"), ("as", "well"), ("because", "of"), ("one", "of"), ("some", "of"), ("out", "of"),
    ("part", "of"), ("the", "same"), ("the", "first"), ("i", "think"), ("let", "us"), ("do", "you"),
];

pub type Pairs = HashMap<(String, String), u32>;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn words(text: &str) -> HashMap<String, u32> {
    let mut m = HashMap::new();
    for w in text.split(|c: char| !is_word(c)).filter(|w| w.chars().count() >= 3) {
        *m.entry(w.to_string()).or_insert(0) += 1;
    }
    m
}

/// (previous word lowercased, next word as written) counts. Sentence punctuation and line breaks break the chain.
pub fn pairs(text: &str) -> Pairs {
    let mut m = Pairs::new();
    for seg in text.split(['.', '!', '?', ';', ':', '\n']) {
        let toks: Vec<&str> = seg.split(|c: char| !(is_word(c) || c == '\'')).filter(|w| !w.is_empty()).collect();
        for w in toks.windows(2) {
            *m.entry((w[0].to_lowercase(), w[1].to_string())).or_insert(0) += 1;
        }
    }
    m
}

/// The word just before the caret when the caret follows exactly one space, at the end of the line.
pub fn context_at(text: &str, caret: usize) -> Option<String> {
    let before: Vec<char> = text.chars().take(caret).collect();
    let after_blank = text.chars().skip(caret).take_while(|c| *c != '\n').all(char::is_whitespace);
    if !after_blank || before.last() != Some(&' ') {
        return None;
    }
    let word: String = before[..before.len() - 1].iter().rev().take_while(|c| is_word(**c) || **c == '\'').collect::<Vec<_>>().into_iter().rev().collect();
    (!word.is_empty()).then(|| word.to_lowercase())
}

/// The word most likely to follow `prev`: what you've written after it, else a common English pairing.
pub fn next_word(prev: &str, doc_text: &str, others: &Pairs) -> Option<String> {
    let mut counts = pairs(doc_text);
    for (k, n) in others {
        *counts.entry(k.clone()).or_insert(0) += n;
    }
    counts
        .into_iter()
        .filter(|((p, _), _)| p == prev)
        .min_by(|a, b| b.1.cmp(&a.1).then(a.0 .1.cmp(&b.0 .1)))
        .map(|((_, w), _)| w)
        .or_else(|| COMMON_PAIRS.iter().find(|(p, _)| *p == prev).map(|(_, w)| w.to_string()))
}

/// The partial word before the caret, only when the caret sits at the end of a word
/// and nothing but blanks follow on the line (so the ghost text can't overlap real text).
pub fn prefix_at(text: &str, caret: usize) -> Option<String> {
    let before: Vec<char> = text.chars().take(caret).collect();
    let after_blank = text.chars().skip(caret).take_while(|c| *c != '\n').all(char::is_whitespace);
    let start = before.iter().rposition(|c| !is_word(*c)).map_or(0, |i| i + 1);
    let prefix: String = before[start..].iter().collect();
    (after_blank && prefix.chars().count() >= 2 && !prefix.chars().all(|c| c.is_ascii_digit())).then_some(prefix)
}

/// The rest of the best matching word. Words you've written win (most frequent, then shortest,
/// then alphabetical); if none match, fall back to the built-in English list (most common first).
pub fn suggest(prefix: &str, doc_text: &str, others: &HashMap<String, u32>) -> Option<String> {
    let mut counts = words(doc_text);
    for (w, n) in others {
        *counts.entry(w.clone()).or_insert(0) += n;
    }
    let (p, plen) = (prefix.to_lowercase(), prefix.chars().count());
    let own = counts
        .into_iter()
        .filter(|(w, _)| w.chars().count() > plen && w.to_lowercase().starts_with(&p))
        .min_by(|a, b| b.1.cmp(&a.1).then(a.0.chars().count().cmp(&b.0.chars().count())).then(a.0.cmp(&b.0)))
        .map(|(w, _)| w);
    // Only 3+ typed letters trigger the dictionary; two letters match too many common words to be useful.
    let word = own.or_else(|| {
        if plen < 3 {
            return None;
        }
        DICT.lines().find(|w| w.chars().count() > plen && w.starts_with(&p)).map(str::to_string)
    })?;
    Some(word.chars().skip(plen).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_only_at_word_end_of_line() {
        assert_eq!(prefix_at("say Hel", 7).as_deref(), Some("Hel"));
        assert_eq!(prefix_at("say Hel  ", 7).as_deref(), Some("Hel"));
        assert_eq!(prefix_at("say Hel there", 7), None); // text follows
        assert_eq!(prefix_at("say H", 5), None); // too short
        assert_eq!(prefix_at("a 12", 4), None); // numbers
        assert_eq!(prefix_at("a Hel\nnext", 5).as_deref(), Some("Hel")); // next line doesn't matter
    }

    #[test]
    fn picks_most_frequent_then_shortest() {
        let text = "hello hello help helpful Hel";
        assert_eq!(suggest("Hel", text, &HashMap::new()).as_deref(), Some("lo"));
        assert_eq!(suggest("hel", "help helpful", &HashMap::new()).as_deref(), Some("p"));
        assert_eq!(suggest("zzq", text, &HashMap::new()), None);
        // words from other open files count too
        let others = words("heliport heliport");
        assert_eq!(suggest("heli", "", &others).as_deref(), Some("port"));
    }

    #[test]
    fn predicts_the_next_word() {
        let none = Pairs::new();
        // learns from what you write
        assert_eq!(next_word("good", "good morning. good morning. good night", &none).as_deref(), Some("morning"));
        // a sentence break stops the chain: "end. Start" is not an (end, Start) pair
        assert_eq!(next_word("end", "the end. Start here", &none), None);
        // falls back to common pairs on an empty document, and your habits beat them
        assert_eq!(next_word("thank", "", &none).as_deref(), Some("you"));
        assert_eq!(next_word("thank", "thank goodness", &none).as_deref(), Some("goodness"));
        assert_eq!(next_word("zzq", "", &none), None);
        // other tabs count too
        assert_eq!(next_word("red", "", &pairs("red fox red fox")).as_deref(), Some("fox"));
    }

    #[test]
    fn context_is_the_word_before_one_trailing_space() {
        assert_eq!(context_at("so thank ", 9).as_deref(), Some("thank"));
        assert_eq!(context_at("so thank", 8), None); // no space yet
        assert_eq!(context_at("end. ", 5), None); // after punctuation
        assert_eq!(context_at("thank  ", 7), None); // two spaces
        assert_eq!(context_at("thank you", 6), None); // text follows
        assert_eq!(context_at("Don't ", 6).as_deref(), Some("don't"));
    }

    #[test]
    fn never_suggests_the_word_being_typed() {
        assert_eq!(suggest("Zqxv", "Zqxv", &HashMap::new()), None);
    }

    #[test]
    fn dictionary_fills_in_when_you_havent_typed_the_word() {
        let none = HashMap::new();
        let sfx = suggest("compu", "", &none).expect("a common word starts with compu");
        assert!(["computer", "computers", "computing"].contains(&format!("compu{sfx}").as_str()));
        assert!(suggest("Hel", "", &none).is_some());
        assert_eq!(suggest("he", "", &none), None); // too short for the dictionary
        // your own words beat the dictionary
        assert_eq!(suggest("hel", "helmsman helmsman", &none).as_deref(), Some("msman"));
        assert!(DICT.lines().count() > 9000);
    }
}
