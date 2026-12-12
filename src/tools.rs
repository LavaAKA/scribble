//! File-system helpers for Quick Open, Find in Folder and bulk rename. No UI in here.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use regex::Regex;

/// Folders that are output or dependencies, not something you search by hand.
const SKIP: [&str; 5] = [".git", "target", "node_modules", "build", ".gradle"];
const MAX_FILES: usize = 20_000;
const MAX_SEARCH_BYTES: u64 = 1_000_000;
pub const MAX_HITS: usize = 500;

/// Every file under `root`, skipping [`SKIP`] folders and links to folders, capped at 20,000.
pub fn walk(root: &Path) -> Vec<PathBuf> {
    let (mut out, mut dirs) = (Vec::new(), vec![root.to_path_buf()]);
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            // file_type() does not follow links, so a link loop can't trap the walk
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if !SKIP.iter().any(|s| e.file_name() == *s) {
                    dirs.push(e.path());
                }
            } else if kind.is_file() {
                out.push(e.path());
                if out.len() >= MAX_FILES {
                    return out;
                }
            }
        }
    }
    out
}

/// Higher is better; None when the letters of `query` don't appear in `name` in order.
pub fn fuzzy(query: &str, name: &str) -> Option<i32> {
    let name: Vec<char> = name.to_lowercase().chars().collect();
    let (mut score, mut at, mut last) = (0i32, 0usize, None::<usize>);
    for q in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let i = at + name[at..].iter().position(|c| *c == q)?;
        // reward runs of letters and letters that start a word
        if last.is_some_and(|l| l + 1 == i) {
            score += 8;
        }
        if i == 0 || !name[i - 1].is_alphanumeric() {
            score += 6;
        }
        score += 1;
        last = Some(i);
        at = i + 1;
    }
    Some(score * 4 - name.len() as i32)
}

/// The best `limit` files for `query`, matched on the file name, then on the path under `root`.
pub fn rank<'a>(query: &str, root: &Path, files: &'a [PathBuf], limit: usize) -> Vec<&'a PathBuf> {
    let mut hits: Vec<(i32, &PathBuf)> = files
        .iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy();
            let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy();
            let score = fuzzy(query, &name).map(|s| s + 1000).or_else(|| fuzzy(query, &rel))?;
            Some((score, p))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    hits.into_iter().take(limit).map(|h| h.1).collect()
}

#[derive(Debug, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    /// 1-based line number.
    pub line: usize,
    /// Char range of the match within the whole (LF-normalized) text.
    pub at: (usize, usize),
    pub preview: String,
}

/// Matches in one file's text.
pub fn hits_in(path: &Path, text: &str, re: &Regex, out: &mut Vec<Hit>) {
    let (mut byte, mut chars, mut line) = (0, 0, 1);
    for m in re.find_iter(text) {
        if m.is_empty() {
            continue;
        }
        if out.len() >= MAX_HITS {
            return;
        }
        let skipped = &text[byte..m.start()];
        chars += skipped.chars().count();
        line += skipped.matches('\n').count();
        let start = chars;
        let ls = text[..m.start()].rfind('\n').map_or(0, |i| i + 1);
        let le = text[m.start()..].find('\n').map_or(text.len(), |i| m.start() + i);
        let preview: String = text[ls..le].trim_start().chars().take(120).collect();
        out.push(Hit { path: path.to_path_buf(), line, at: (start, start + m.as_str().chars().count()), preview });
        chars += m.as_str().chars().count();
        line += m.as_str().matches('\n').count();
        byte = m.end();
    }
}

/// Search every text file under `root`. Binary files and files over 1 MB are skipped.
pub fn search(root: &Path, re: &Regex) -> Vec<Hit> {
    let mut out = Vec::new();
    let mut files = walk(root);
    files.sort();
    for path in files {
        if fs::metadata(&path).map_or(true, |m| m.len() > MAX_SEARCH_BYTES) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        // UTF-16 is full of NUL bytes but has a byte-order mark
        let utf16 = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
        if !utf16 && bytes.iter().take(8000).any(|b| *b == 0) {
            continue;
        }
        let text = crate::codec::decode(&bytes).text;
        hits_in(&path, &text, re, &mut out);
        if out.len() >= MAX_HITS {
            break;
        }
    }
    out
}

/// Replace `find` with `replace` in each name. Returns only the names that change, or why it can't be done safely.
pub fn plan_rename(names: &[String], find: &str, replace: &str) -> Result<Vec<(String, String)>, String> {
    if find.is_empty() {
        return Ok(vec![]);
    }
    // Windows file names ignore case, so compare that way
    let existing: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let mut targets = HashSet::new();
    let mut plan = Vec::new();
    for old in names {
        let new = old.replace(find, replace);
        if new == *old {
            continue;
        }
        if new.trim().is_empty() || new.ends_with(['.', ' ']) || new.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
            return Err(format!("\"{new}\" isn't a valid name"));
        }
        let low = new.to_lowercase();
        if low != old.to_lowercase() && existing.contains(&low) {
            return Err(format!("\"{new}\" already exists"));
        }
        if !targets.insert(low) {
            return Err(format!("two files would both become \"{new}\""));
        }
        plan.push((old.clone(), new));
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_word_starts_and_runs() {
        assert!(fuzzy("xyz", "main.rs").is_none());
        assert!(fuzzy("mr", "main.rs").is_some());
        assert!(fuzzy("main", "main.rs") > fuzzy("main", "domain.rs"));
        let files = [PathBuf::from("r/src/domain.rs"), PathBuf::from("r/src/main.rs"), PathBuf::from("r/readme.md")];
        assert_eq!(rank("main", Path::new("r"), &files, 5)[0], &files[1]);
        assert_eq!(rank("src", Path::new("r"), &files, 5).len(), 2); // falls back to the path
    }

    #[test]
    fn hits_report_line_and_char_range() {
        let mut out = vec![];
        hits_in(Path::new("a"), "é one\n  two one\n", &crate::find::build("one", false, false, false).unwrap(), &mut out);
        assert_eq!(out.iter().map(|h| (h.line, h.at)).collect::<Vec<_>>(), [(1, (2, 5)), (2, (12, 15))]);
        assert_eq!(out[1].preview, "two one");
    }

    #[test]
    fn search_skips_binaries_and_build_folders() {
        let root = std::env::temp_dir().join(format!("scribble-search-{}", std::process::id()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("build")).unwrap();
        fs::write(root.join("src/a.txt"), "needle").unwrap();
        fs::write(root.join("build/b.txt"), "needle").unwrap();
        fs::write(root.join("c.bin"), b"needle\0\0").unwrap();
        let hits = search(&root, &crate::find::build("needle", false, false, false).unwrap());
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(hits.len(), 1);
        assert!(hits[0].path.ends_with("a.txt"));
    }

    #[test]
    fn rename_plan_refuses_collisions() {
        let names: Vec<String> = ["img_1.png", "img_2.png", "pic_1.png", "notes"].map(String::from).to_vec();
        assert_eq!(plan_rename(&names, "img", "photo").unwrap().len(), 2);
        assert!(plan_rename(&names, "img", "pic").is_err()); // pic_1.png exists
        assert!(plan_rename(&names, "_2", "_1").is_err());
        assert!(plan_rename(&names, "notes", "").is_err());
        assert!(plan_rename(&names, "img", "a/b").is_err());
        assert_eq!(plan_rename(&names, "notes", "Notes").unwrap().len(), 1); // case-only change is fine
        assert!(plan_rename(&names, "", "x").unwrap().is_empty());
    }
}
