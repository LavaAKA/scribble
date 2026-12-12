//! Tiny line-oriented syntax highlighter. Good enough for colors, not a parser.

use eframe::egui::{text::LayoutJob, Color32, FontId, TextFormat};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Plain,
    Keyword,
    Str,
    Number,
    Comment,
    Heading,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Plain,
    Rust,
    Python,
    Script, // JS / TS / Java / C-likes
    Kotlin,
    Shell,
    PowerShell,
    Batch,
    Docker,
    Sql,
    Lua,
    Ruby,
    Css,
    Markup, // HTML / XML / SVG
    Json,
    Toml, // and ini, properties, .env, ignore files
    Yaml,
    Markdown,
}

impl Lang {
    /// By extension, or by the whole name for files like `Dockerfile` and `gradlew`.
    pub fn from_path(path: &std::path::Path) -> Lang {
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_ascii_lowercase());
        match name.as_str() {
            "dockerfile" => Lang::Docker,
            "makefile" | "gradlew" | ".bashrc" | ".zshrc" | ".profile" => Lang::Shell,
            ".gitignore" | ".gitattributes" | ".dockerignore" | ".editorconfig" | ".env" | "gemfile.lock" | "cargo.lock" => Lang::Toml,
            "gemfile" | "rakefile" => Lang::Ruby,
            _ => Lang::from_ext(name.rsplit_once('.').map_or("", |(_, e)| e)),
        }
    }

    pub fn from_ext(ext: &str) -> Lang {
        match ext.to_ascii_lowercase().as_str() {
            "rs" => Lang::Rust,
            "py" | "pyw" => Lang::Python,
            "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "java" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "go" | "swift" | "dart" | "scala" | "php" | "gradle" | "groovy" | "proto" | "zig" => Lang::Script,
            "kt" | "kts" => Lang::Kotlin,
            "sh" | "bash" | "zsh" | "fish" | "mk" => Lang::Shell,
            "ps1" | "psm1" | "psd1" => Lang::PowerShell,
            "bat" | "cmd" => Lang::Batch,
            "dockerfile" => Lang::Docker,
            "sql" => Lang::Sql,
            "lua" => Lang::Lua,
            "rb" => Lang::Ruby,
            "css" | "scss" | "less" => Lang::Css,
            "html" | "htm" | "xhtml" | "xml" | "svg" | "vue" | "svelte" | "xaml" | "csproj" | "plist" => Lang::Markup,
            "json" | "jsonc" | "json5" | "webmanifest" => Lang::Json,
            "toml" | "ini" | "cfg" | "conf" | "properties" | "env" => Lang::Toml,
            "yaml" | "yml" => Lang::Yaml,
            "md" | "markdown" => Lang::Markdown,
            _ => Lang::Plain,
        }
    }

    /// What Ctrl+/ types; empty when the language only has block comments.
    pub fn comment_prefix(self) -> &'static str {
        match self {
            Lang::Rust | Lang::Script | Lang::Kotlin | Lang::Json => "//",
            Lang::Sql | Lang::Lua => "--",
            Lang::Batch => "::",
            Lang::Css | Lang::Markup => "",
            _ => "#",
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Lang::Rust => &["fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "use", "mod", "match", "if", "else", "for", "while", "loop", "return", "self", "Self", "const", "static", "as", "in", "where", "async", "await", "move", "ref", "true", "false", "type", "crate", "super", "break", "continue", "unsafe", "dyn"],
            Lang::Python => &["def", "class", "import", "from", "as", "if", "elif", "else", "for", "while", "return", "with", "try", "except", "finally", "raise", "lambda", "pass", "break", "continue", "None", "True", "False", "and", "or", "not", "in", "is", "yield", "async", "await", "global"],
            Lang::Script => &["function", "const", "let", "var", "if", "else", "for", "while", "return", "class", "new", "import", "export", "from", "async", "await", "try", "catch", "finally", "throw", "switch", "case", "break", "continue", "null", "undefined", "true", "false", "this", "public", "private", "static", "void", "int", "string", "interface", "type", "func", "package"],
            Lang::Kotlin => &["fun", "val", "var", "class", "object", "interface", "data", "sealed", "enum", "companion", "override", "private", "public", "internal", "protected", "open", "abstract", "final", "lateinit", "const", "suspend", "inline", "if", "else", "when", "for", "while", "do", "return", "break", "continue", "try", "catch", "finally", "throw", "import", "package", "is", "as", "in", "by", "this", "super", "null", "true", "false"],
            Lang::Shell => &["if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until", "case", "esac", "function", "return", "local", "export", "echo", "exit", "set", "unset", "shift", "read", "cd", "source", "eval", "exec", "trap", "true", "false"],
            Lang::PowerShell => &["function", "param", "if", "else", "elseif", "foreach", "for", "while", "do", "switch", "return", "break", "continue", "try", "catch", "finally", "throw", "begin", "process", "end", "in", "class", "enum", "exit", "trap", "filter", "using"],
            Lang::Batch => &["echo", "set", "if", "else", "for", "in", "do", "goto", "call", "exit", "setlocal", "endlocal", "not", "exist", "defined", "errorlevel", "pause", "start", "cd", "pushd", "popd", "shift", "off", "on"],
            Lang::Docker => &["FROM", "RUN", "CMD", "LABEL", "EXPOSE", "ENV", "ADD", "COPY", "ENTRYPOINT", "VOLUME", "USER", "WORKDIR", "ARG", "ONBUILD", "STOPSIGNAL", "HEALTHCHECK", "SHELL", "AS"],
            Lang::Sql => &["select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create", "table", "drop", "alter", "add", "column", "index", "view", "join", "left", "right", "inner", "outer", "on", "as", "and", "or", "not", "null", "is", "in", "like", "between", "order", "by", "group", "having", "limit", "offset", "distinct", "union", "all", "primary", "key", "foreign", "references", "default", "exists", "case", "when", "then", "else", "end", "count", "sum", "avg", "min", "max", "int", "integer", "text", "varchar", "boolean", "begin", "commit", "rollback", "with"],
            Lang::Lua => &["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"],
            Lang::Ruby => &["def", "end", "class", "module", "if", "elsif", "else", "unless", "while", "until", "for", "in", "do", "return", "yield", "begin", "rescue", "ensure", "raise", "require", "include", "attr_accessor", "self", "nil", "true", "false", "and", "or", "not", "case", "when", "then", "super", "puts"],
            Lang::Json | Lang::Toml => &["true", "false", "null"],
            _ => &[],
        }
    }

    /// Languages whose keywords may be typed in any case.
    fn any_case(self) -> bool {
        matches!(self, Lang::Sql | Lang::Batch | Lang::PowerShell)
    }

    fn block(self) -> Option<(&'static str, &'static str)> {
        match self {
            Lang::Rust | Lang::Script | Lang::Kotlin | Lang::Css | Lang::Sql => Some(("/*", "*/")),
            Lang::PowerShell => Some(("<#", "#>")),
            Lang::Lua => Some(("--[[", "]]")),
            _ => None,
        }
    }

    /// Does a line comment start at `i`?
    fn comment_at(self, text: &str, i: usize) -> bool {
        let rest = &text[i..];
        let starts_line = || text[..i].chars().rev().take_while(|c| *c != '\n').all(|c| c.is_whitespace() || c == '@');
        match self {
            Lang::Css | Lang::Markup => false,
            // `rem` is only a command at the start of a line
            Lang::Batch => (rest.starts_with("::") || rest.get(..4).is_some_and(|r| r.eq_ignore_ascii_case("rem "))) && starts_line(),
            // `$#` and `${x#y}` are not comments
            Lang::Shell | Lang::Docker => rest.starts_with('#') && text[..i].chars().next_back().is_none_or(char::is_whitespace),
            _ => rest.starts_with(self.comment_prefix()),
        }
    }
}

/// HTML / XML: tags, attribute names, quoted values and `<!-- -->`. Text between tags stays plain,
/// so an apostrophe in a sentence does not start a string.
fn markup(text: &str, push: &mut impl FnMut(usize, usize, Kind)) {
    let (mut i, mut in_tag) = (0, false);
    let name_end = |from: usize| text[from..].find(|c: char| !(c.is_alphanumeric() || "-_:.".contains(c))).map_or(text.len(), |e| from + e);
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap();
        let (end, kind) = if rest.starts_with("<!--") {
            (rest.find("-->").map_or(text.len(), |e| i + e + 3), Kind::Comment)
        } else if !in_tag && c == '<' && rest[1..].starts_with(|n: char| n.is_alphabetic() || "/!?".contains(n)) {
            in_tag = true;
            let skip = if rest[1..].starts_with(['/', '!', '?']) { 2 } else { 1 };
            (name_end(i + skip), Kind::Keyword)
        } else if in_tag && c == '>' {
            in_tag = false;
            (i + 1, Kind::Keyword)
        } else if in_tag && (rest.starts_with("/>") || rest.starts_with("?>")) {
            in_tag = false;
            (i + 2, Kind::Keyword)
        } else if in_tag && (c == '"' || c == '\'') {
            (rest[1..].find(c).map_or(text.len(), |e| i + e + 2), Kind::Str)
        } else if in_tag && c.is_alphabetic() {
            (name_end(i), Kind::Heading)
        } else {
            (i + c.len_utf8(), Kind::Plain)
        };
        push(i, end, kind);
        i = end;
    }
}

/// Splits `text` into contiguous (byte range, kind) segments that cover it exactly.
pub fn segments(text: &str, lang: Lang) -> Vec<(usize, usize, Kind)> {
    let mut out: Vec<(usize, usize, Kind)> = Vec::new();
    let mut push = |a: usize, b: usize, k: Kind| {
        if a == b {
            return;
        }
        match out.last_mut() {
            Some(l) if l.2 == k && l.1 == a => l.1 = b,
            _ => out.push((a, b, k)),
        }
    };
    if lang == Lang::Plain {
        push(0, text.len(), Kind::Plain);
        return out;
    }
    if lang == Lang::Markdown {
        let (mut pos, mut fence) = (0, false);
        for line in text.split_inclusive('\n') {
            let t = line.trim_start();
            let kind = if t.starts_with("```") {
                fence = !fence;
                Kind::Comment
            } else if fence {
                Kind::Str
            } else if t.starts_with('#') {
                Kind::Heading
            } else if t.starts_with("> ") {
                Kind::Comment
            } else if t.starts_with("- ") || t.starts_with("* ") {
                Kind::Keyword
            } else {
                Kind::Plain
            };
            push(pos, pos + line.len(), kind);
            pos += line.len();
        }
        return out;
    }

    if lang == Lang::Yaml {
        yaml(text, &mut push);
        return out;
    }

    if lang == Lang::Markup {
        markup(text, &mut push);
        return out;
    }

    let kws = lang.keywords();
    let block = lang.block();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap();
        let prev_ident = text[..i].chars().next_back().is_some_and(|p| p.is_alphanumeric() || p == '_');
        if let Some((open, close)) = block.filter(|(o, _)| rest.starts_with(o)) {
            let end = rest[open.len()..].find(close).map_or(text.len(), |e| i + open.len() + e + close.len());
            push(i, end, Kind::Comment);
            i = end;
        } else if lang.comment_at(text, i) {
            let end = rest.find('\n').map_or(text.len(), |e| i + e);
            push(i, end, Kind::Comment);
            i = end;
        } else if c == '"' || c == '\'' || c == '`' {
            let mut end = text.len();
            let mut esc = false;
            for (off, ch) in rest.char_indices().skip(1) {
                if ch == '\n' {
                    end = i + off;
                    break;
                }
                if esc {
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == c {
                    end = i + off + ch.len_utf8();
                    break;
                }
            }
            push(i, end, Kind::Str);
            i = end;
        } else if c.is_ascii_digit() && !prev_ident {
            let n = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')).unwrap_or(rest.len());
            push(i, i + n, Kind::Number);
            i += n;
        } else if lang == Lang::Css && (c.is_alphabetic() || c == '-' || c == '@') {
            // `@rules`, and a `property:` at the start of a declaration
            let n = rest[c.len_utf8()..].find(|ch: char| !(ch.is_alphanumeric() || ch == '-' || ch == '_')).map_or(rest.len(), |e| e + c.len_utf8());
            let before = text[..i].trim_end();
            let declares = rest[n..].trim_start().starts_with(':') && (before.ends_with(['{', ';']) || before.ends_with("*/"));
            push(i, i + n, if c == '@' { Kind::Keyword } else if declares { Kind::Heading } else { Kind::Plain });
            i += n;
        } else if c.is_alphabetic() || c == '_' {
            let n = rest.find(|ch: char| !(ch.is_alphanumeric() || ch == '_')).unwrap_or(rest.len());
            let word = &rest[..n];
            let known = if lang.any_case() { kws.iter().any(|k| k.eq_ignore_ascii_case(word)) } else { kws.contains(&word) };
            push(i, i + n, if known { Kind::Keyword } else { Kind::Plain });
            i += n;
        } else {
            push(i, i + c.len_utf8(), Kind::Plain);
            i += c.len_utf8();
        }
    }
    out
}

/// YAML by line: keys, `- ` items, anchors/aliases/tags, quoted strings, numbers, true/false/null,
/// `---` document marks, `#` comments, and `|` / `>` block scalars (their body counts as a string).
/// shortcut: flow maps like {a: 1} are colored by token, not parsed; upgrade if that matters.
fn yaml(text: &str, push: &mut impl FnMut(usize, usize, Kind)) {
    const WORDS: [&str; 12] = ["true", "false", "null", "yes", "no", "on", "off", "~", "True", "False", "Null", "NULL"];
    let (mut pos, mut block): (usize, Option<usize>) = (0, None);
    for line in text.split_inclusive('\n') {
        let base = pos;
        pos += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let indent = body.len() - body.trim_start().len();
        if let Some(bi) = block {
            if body.trim().is_empty() || indent > bi {
                push(base, pos, Kind::Str);
                continue;
            }
            block = None;
        }
        let t = &body[indent..];
        if indent == 0 && (t.starts_with("---") || t.starts_with("...")) && (t.len() == 3 || t[3..].starts_with(' ')) {
            push(base, pos, Kind::Heading);
            continue;
        }
        push(base, base + indent, Kind::Plain);
        let mut j = indent;
        while body[j..].starts_with("- ") || &body[j..] == "-" {
            push(base + j, base + j + 1, Kind::Keyword);
            let sp = body[j + 1..].len() - body[j + 1..].trim_start().len();
            push(base + j + 1, base + j + 1 + sp, Kind::Plain);
            j += 1 + sp;
        }
        // a key is `word:` or `"quoted":` followed by a space or the end of the line
        let rest = &body[j..];
        let key_end = if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            rest[1..].find(q).map(|e| e + 2).filter(|e| rest[*e..].starts_with(':'))
        } else {
            rest.match_indices(':').map(|(i, _)| i).find(|i| rest[i + 1..].is_empty() || rest[i + 1..].starts_with(' '))
        };
        if let Some(k) = key_end.filter(|k| !rest[..*k].starts_with('#') && !rest[..*k].contains(" #")) {
            push(base + j, base + j + k, Kind::Heading);
            push(base + j + k, base + j + k + 1, Kind::Plain);
            j += k + 1;
        }
        while j < body.len() {
            let r = &body[j..];
            let c = r.chars().next().unwrap();
            let after_space = j == 0 || body[..j].ends_with(char::is_whitespace);
            let (end, kind) = if c.is_whitespace() {
                (j + r.len() - r.trim_start().len(), Kind::Plain)
            } else if c == '#' && after_space {
                (body.len(), Kind::Comment)
            } else if c == '"' || c == '\'' {
                let (mut esc, mut end) = (false, body.len());
                for (o, ch) in r.char_indices().skip(1) {
                    if esc {
                        esc = false;
                    } else if ch == '\\' && c == '"' {
                        esc = true;
                    } else if ch == c {
                        end = j + o + 1;
                        break;
                    }
                }
                (end, Kind::Str)
            } else {
                let n = r[c.len_utf8()..].find(|ch: char| ch.is_whitespace() || ",[]{}".contains(ch)).map_or(r.len(), |e| e + c.len_utf8());
                let tok = &r[..n];
                let tail = body[j + n..].trim_start();
                let kind = if matches!(c, '&' | '*' | '!') && n > 1 || WORDS.contains(&tok) {
                    Kind::Keyword
                } else if tok.parse::<f64>().is_ok() || tok.strip_prefix("0x").is_some_and(|h| u64::from_str_radix(h, 16).is_ok()) {
                    Kind::Number
                } else if (c == '|' || c == '>') && tok[1..].chars().all(|d| matches!(d, '+' | '-') || d.is_ascii_digit()) && (tail.is_empty() || tail.starts_with('#')) {
                    block = Some(indent);
                    Kind::Keyword
                } else {
                    Kind::Plain
                };
                (j + n, kind)
            };
            push(base + j, base + end, kind);
            j = end;
        }
        push(base + body.len(), pos, Kind::Plain);
    }
}

pub fn color(kind: Kind, dark: bool, plain: Color32) -> Color32 {
    let (d, l) = match kind {
        Kind::Plain => return plain,
        Kind::Keyword => (Color32::from_rgb(197, 134, 192), Color32::from_rgb(160, 40, 160)),
        Kind::Str => (Color32::from_rgb(206, 145, 120), Color32::from_rgb(163, 21, 21)),
        Kind::Number => (Color32::from_rgb(181, 206, 168), Color32::from_rgb(9, 134, 88)),
        Kind::Comment => (Color32::from_rgb(106, 153, 85), Color32::from_rgb(0, 128, 0)),
        Kind::Heading => (Color32::from_rgb(86, 156, 214), Color32::from_rgb(0, 80, 160)),
    };
    if dark { d } else { l }
}

pub fn layout_job(text: &str, lang: Lang, font: FontId, line_height: f32, wrap: f32, dark: bool, plain: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    for (a, b, k) in segments(text, lang) {
        job.append(
            &text[a..b],
            0.0,
            TextFormat { font_id: font.clone(), color: color(k, dark, plain), line_height: Some(line_height), ..Default::default() },
        );
    }
    if job.sections.is_empty() {
        job.append("", 0.0, TextFormat { font_id: font, color: plain, line_height: Some(line_height), ..Default::default() });
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers(text: &str, lang: Lang) {
        let segs = segments(text, lang);
        let mut at = 0;
        for (a, b, _) in &segs {
            assert_eq!(*a, at, "gap/overlap in {text:?}");
            at = *b;
        }
        assert_eq!(at, text.len(), "{text:?}");
    }

    fn kind_of(text: &str, needle: &str) -> Kind {
        let at = text.find(needle).unwrap();
        segments(text, Lang::Yaml).into_iter().find(|(a, b, _)| *a <= at && at < *b).unwrap().2
    }

    #[test]
    fn yaml_colors_keys_values_and_blocks() {
        let t = "---\nname: \"Scribble\" # editor\nport: 8080\non: true\nlist:\n  - &a item\n  - *a\nnote: |\n  not: a key\n  # not a comment\nafter: ~\nurl: http://x.io/#frag\n";
        assert_eq!(kind_of(t, "---"), Kind::Heading);
        assert_eq!(kind_of(t, "name"), Kind::Heading);
        assert_eq!(kind_of(t, "\"Scribble"), Kind::Str);
        assert_eq!(kind_of(t, "# editor"), Kind::Comment);
        assert_eq!(kind_of(t, "8080"), Kind::Number);
        assert_eq!(kind_of(t, "true"), Kind::Keyword);
        assert_eq!(kind_of(t, "&a"), Kind::Keyword);
        assert_eq!(kind_of(t, "*a"), Kind::Keyword);
        assert_eq!(kind_of(t, "not: a key"), Kind::Str);
        assert_eq!(kind_of(t, "# not a comment"), Kind::Str);
        assert_eq!(kind_of(t, "after"), Kind::Heading); // block scalar ended
        assert_eq!(kind_of(t, "~"), Kind::Keyword);
        assert_eq!(kind_of(t, "#frag"), Kind::Plain); // # inside a word is not a comment
    }

    fn at(text: &str, lang: Lang, needle: &str) -> Kind {
        let i = text.find(needle).unwrap();
        segments(text, lang).into_iter().find(|(a, b, _)| *a <= i && i < *b).unwrap().2
    }

    #[test]
    fn new_languages_color_the_right_things() {
        assert_eq!(at("val x = 1 // c", Lang::Kotlin, "val"), Kind::Keyword);
        assert_eq!(at("SELECT a -- c", Lang::Sql, "SELECT"), Kind::Keyword);
        assert_eq!(at("SELECT a -- c", Lang::Sql, "--"), Kind::Comment);
        assert_eq!(at("n=$# # c", Lang::Shell, "$#"), Kind::Plain);
        assert_eq!(at("n=$# # c", Lang::Shell, "# c"), Kind::Comment);
        assert_eq!(at("@ReM note", Lang::Batch, "ReM"), Kind::Comment);
        assert_eq!(at("echo rem x", Lang::Batch, "rem"), Kind::Plain);
        assert_eq!(at("<# a\nb #> Function f", Lang::PowerShell, "b"), Kind::Comment);
        assert_eq!(at("<# a\nb #> Function f", Lang::PowerShell, "Function"), Kind::Keyword);
        let html = "<p class=\"big\">it's here</p><!-- no -->";
        assert_eq!(at(html, Lang::Markup, "<p"), Kind::Keyword);
        assert_eq!(at(html, Lang::Markup, "class"), Kind::Heading);
        assert_eq!(at(html, Lang::Markup, "\"big"), Kind::Str);
        assert_eq!(at(html, Lang::Markup, "'s"), Kind::Plain);
        assert_eq!(at(html, Lang::Markup, "no"), Kind::Comment);
        let css = "a:hover { color: #fff; }";
        assert_eq!(at(css, Lang::Css, "color"), Kind::Heading);
        assert_eq!(at(css, Lang::Css, "a:"), Kind::Plain);
    }

    #[test]
    fn file_names_pick_the_language() {
        let lang = |p: &str| Lang::from_path(std::path::Path::new(p));
        assert_eq!(lang("x/Dockerfile"), Lang::Docker);
        assert_eq!(lang("gradlew"), Lang::Shell);
        assert_eq!(lang("build.gradle.KTS"), Lang::Kotlin);
        assert_eq!(lang(".gitignore"), Lang::Toml);
        assert_eq!(lang("notes.txt"), Lang::Plain);
    }

    #[test]
    fn segments_always_cover_the_text_exactly() {
        let samples = ["", "fn main() { let s = \"hi\\\"x\"; } // c\n/* b\nc */ 12.5e3", "unterminated \"str\nnext", "héllo ✓ 'é' `x", "/* open", "<a href=\"x", "<!-- é", "</", "<# é", "--[[ x", "REM é", "remé", "@é -x: é", "a: |\n  x\n- - b: \"q", "k: 'it''s", "é: ü # ✓\r\n- ", ":", "- ", "# H\n- a\n```\ncode\n```\n> q"];
        for t in samples {
            for l in [Lang::Plain, Lang::Rust, Lang::Python, Lang::Script, Lang::Json, Lang::Toml, Lang::Yaml, Lang::Markdown, Lang::Kotlin, Lang::Shell, Lang::PowerShell, Lang::Batch, Lang::Docker, Lang::Sql, Lang::Lua, Lang::Ruby, Lang::Css, Lang::Markup] {
                covers(t, l);
            }
        }
    }

    #[test]
    fn classifies_basic_tokens() {
        let kinds: Vec<Kind> = segments("let x = 1 // hi", Lang::Rust).iter().map(|s| s.2).collect();
        assert_eq!(kinds, [Kind::Keyword, Kind::Plain, Kind::Number, Kind::Plain, Kind::Comment]);
    }
}
