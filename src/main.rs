#![cfg_attr(not(test), windows_subsystem = "windows")] // no console window

mod codec;
mod dialogs;
mod tools;
mod win;
mod complete;
mod edit;
mod find;
mod fileicons;
mod icons;
mod inline;
mod keys;
mod panda;
mod settings;
mod settings_ui;
mod syntax;

use codec::Enc;
use eframe::egui::{
    self, text::{CCursor, CCursorRange}, Align, Color32, Context, Event, FontFamily, FontId, Key, KeyboardShortcut,
    Modifiers, RichText, Vec2,
};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use settings::{Settings, Theme};
use std::{
    collections::{hash_map::DefaultHasher, BTreeSet, HashMap},
    env, fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use syntax::Lang;

// ---------------------------------------------------------------- commands

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cmd {
    New, Open, OpenFolder, Reload, Save, SaveAs, ExportHtml, CloseTab, NextTab, PrevTab, Exit,
    Find, Replace, FindNext, FindPrev, Goto, Dup, DelLine, MoveUp, MoveDown, Comment, Indent, Unindent,
    Trim, Sort, Dedupe, Upper, Lower, Title, Timestamp,
    Wrap, LineNumbers, Whitespace, CurrentLine, Typewriter, Preview, Sidebar, Distraction, ZoomIn, ZoomOut, ZoomReset,
    SetTheme(Theme),
    Palette, BookmarkToggle, BookmarkNext, Compare, Settings,
    Bold, Italic, Underline, Strike, InlineCode, BulletList, Quote, ClearStyles, Toolbar,
    QuickOpen, FindInFolder, BulkRename, SplitView, SpellCheck, ReopenTab,
}

impl Cmd {
    fn title(self) -> String {
        use Cmd::*;
        match self {
            New => "New Tab", Open => "Open...", OpenFolder => "Open Folder...", Reload => "Reload from Disk", Save => "Save",
            SaveAs => "Save As...", ExportHtml => "Export as HTML...", CloseTab => "Close Tab", NextTab => "Next Tab",
            PrevTab => "Previous Tab", Exit => "Exit", Find => "Find...", Replace => "Find and Replace...",
            FindNext => "Find Next", FindPrev => "Find Previous", Goto => "Go to Line...", Dup => "Duplicate Line",
            DelLine => "Delete Line", MoveUp => "Move Line Up", MoveDown => "Move Line Down",
            Comment => "Toggle Comment", Indent => "Indent", Unindent => "Unindent", Trim => "Trim Trailing Spaces",
            Sort => "Sort Lines", Dedupe => "Remove Duplicate Lines", Upper => "UPPERCASE", Lower => "lowercase",
            Title => "Title Case", Timestamp => "Insert Date/Time", Wrap => "Word Wrap", LineNumbers => "Line Numbers",
            Whitespace => "Show Whitespace", CurrentLine => "Highlight Current Line", Typewriter => "Typewriter Mode",
            Preview => "Markdown Preview", Sidebar => "Folder Sidebar", Distraction => "Distraction-Free Mode",
            ZoomIn => "Zoom In", ZoomOut => "Zoom Out", ZoomReset => "Reset Zoom", Palette => "Command Palette...",
            BookmarkToggle => "Toggle Bookmark", BookmarkNext => "Next Bookmark", Compare => "Compare with File...",
            Settings => "Settings...", Bold => "Bold", Italic => "Italic", Underline => "Underline",
            Strike => "Strikethrough", InlineCode => "Inline Code", BulletList => "Bullet List", Quote => "Quote",
            ClearStyles => "Clear Styles", Toolbar => "Formatting Toolbar",
            QuickOpen => "Quick Open...", FindInFolder => "Find in Folder...", BulkRename => "Bulk Rename Files...",
            SplitView => "Split View", SpellCheck => "Spell Check", ReopenTab => "Reopen Closed Tab",
            SetTheme(t) => return format!("Theme: {}", t.name()),
        }
        .to_string()
    }

    fn icon(self) -> Option<char> {
        use Cmd::*;
        Some(match self {
            New => icons::PLUS, Open | OpenFolder => icons::FOLDER_OPEN, Reload => icons::REFRESH, Save | SaveAs => icons::DISK,
            ExportHtml => icons::FILE_EXPORT, CloseTab => icons::CROSS_SMALL, Exit => icons::CROSS, Find => icons::SEARCH,
            Replace => icons::EDIT, Dup => icons::COPY, DelLine => icons::TRASH, MoveUp => icons::ANGLE_SMALL_UP,
            MoveDown => icons::ANGLE_SMALL_DOWN, Comment | InlineCode => icons::BRACKETS_CURLY, Trim | ClearStyles => icons::ERASER,
            Sort => icons::SORT_ALPHA_DOWN, Timestamp => icons::CLOCK, Preview => icons::EYE, Sidebar => icons::FOLDER_OPEN,
            Distraction => icons::EXPAND, ZoomIn | ZoomOut | ZoomReset | Upper | Lower | Title => icons::TEXT_SIZE,
            Palette => icons::SPARKLES, BookmarkToggle | BookmarkNext => icons::BOOKMARK, Settings => icons::SETTINGS,
            SetTheme(_) => icons::PALETTE, Bold => icons::BOLD, Italic => icons::ITALIC, Underline => icons::UNDERLINE,
            Strike => icons::STRIKETHROUGH, BulletList => icons::LIST, Quote => icons::QUOTE_RIGHT, Toolbar => icons::TEXT,
            QuickOpen | FindInFolder => icons::SEARCH, BulkRename => icons::EDIT, SplitView => icons::WINDOW_MAXIMIZE, SpellCheck => icons::CHECK,
            _ => return None,
        })
    }

    /// The name a command is saved under in the settings file.
    fn id(self) -> String {
        format!("{self:?}")
    }

    /// What the command is bound to now: the user's choice, else the default.
    fn shortcut(self) -> Option<KeyboardShortcut> {
        keys::effective(&self.id(), self.default_shortcut())
    }

    fn default_shortcut(self) -> Option<KeyboardShortcut> {
        use Cmd::*;
        let (c, s, a, n) = (Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::ALT, Modifiers::NONE);
        let cs = c | s;
        let (m, k) = match self {
            New => (c, Key::T), Open => (c, Key::O), Save => (c, Key::S), SaveAs => (cs, Key::S), CloseTab => (c, Key::W),
            NextTab => (c, Key::Tab), PrevTab => (cs, Key::Tab), Find => (c, Key::F), Replace => (c, Key::H),
            FindNext => (n, Key::F3), FindPrev => (s, Key::F3), Goto => (c, Key::G), Dup => (c, Key::D),
            DelLine => (cs, Key::K), MoveUp => (a, Key::ArrowUp), MoveDown => (a, Key::ArrowDown),
            Comment => (c, Key::Slash), Timestamp => (n, Key::F5), Distraction => (n, Key::F11), ZoomIn => (c, Key::Equals),
            ZoomOut => (c, Key::Minus), ZoomReset => (c, Key::Num0), Sidebar => (cs, Key::B), Palette => (cs, Key::P),
            Bold => (c, Key::B), Italic => (c, Key::I), Underline => (c, Key::U), Strike => (cs, Key::X),
            InlineCode => (c, Key::E), BulletList => (cs, Key::L), Quote => (cs, Key::Q), ClearStyles => (c, Key::Backslash),
            BookmarkToggle => (c, Key::F2), BookmarkNext => (n, Key::F2),
            QuickOpen => (c, Key::P), FindInFolder => (cs, Key::F), SplitView => (c | a, Key::S),
            ReopenTab => (cs, Key::T), OpenFolder => (cs, Key::O), Reload => (c, Key::R), ExportHtml => (cs, Key::E),
            Exit => (c, Key::Q), Settings => (c, Key::Comma), Preview => (cs, Key::M), Wrap => (a, Key::Z),
            LineNumbers => (a, Key::L), Whitespace => (a, Key::W), Typewriter => (a, Key::T), Indent => (c, Key::CloseBracket),
            Unindent => (c, Key::OpenBracket), Trim => (cs, Key::I), Upper => (cs, Key::U), Lower => (a | s, Key::U),
            SpellCheck => (n, Key::F7), BulkRename => (cs, Key::H), Compare => (c | a, Key::D),
            _ => return None,
        };
        Some(KeyboardShortcut::new(m, k))
    }

    fn all() -> Vec<Cmd> {
        use Cmd::*;
        let mut v = vec![
            New, Open, OpenFolder, Reload, Save, SaveAs, ExportHtml, CloseTab, NextTab, PrevTab, Exit, Find, Replace,
            FindNext, FindPrev, Goto, Dup, DelLine, MoveUp, MoveDown, Comment, Indent, Unindent, Trim, Sort, Dedupe,
            Upper, Lower, Title, Timestamp, Wrap, LineNumbers, Whitespace, CurrentLine, Typewriter, Preview, Sidebar,
            Distraction, ZoomIn, ZoomOut, ZoomReset, BookmarkToggle, BookmarkNext, Compare, Settings,
            Bold, Italic, Underline, Strike, InlineCode, BulletList, Quote, ClearStyles, Toolbar,
            QuickOpen, FindInFolder, BulkRename, SplitView, SpellCheck, ReopenTab,
        ];
        v.extend(Theme::ALL.map(SetTheme));
        v
    }
}

// ---------------------------------------------------------------- documents

type LayoutKey = (u64, u32, u32, u32, bool, bool, Lang, [u8; 4], (usize, usize));

struct Doc {
    uid: u64,
    text: String,
    path: Option<PathBuf>,
    dirty: bool,
    enc: Enc,
    crlf: bool,
    mtime: Option<SystemTime>,
    disk_changed: bool,
    /// shortcut: bookmarks are line numbers and don't follow edits, upgrade by tracking line inserts/deletes
    bookmarks: BTreeSet<usize>,
    cache: Option<(LayoutKey, Arc<egui::Galley>)>,
    scroll_to_cursor: bool,
    last_cursor: Option<usize>,
    stats: (u64, usize, usize), // text hash, chars, words
}

#[allow(deprecated)] // Id::new is the simple stable-id constructor; the replacement API is heavier than it's worth here
fn eid(k: impl Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::new(k)
}

fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The bold sibling of a font file (consola.ttf -> consolab.ttf, segoeui.ttf -> segoeuib.ttf, arial.ttf -> arialbd.ttf).
fn bold_file(path: &std::path::Path) -> Option<Vec<u8>> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    ["b", "bd", "-Bold", "Bold", "-bold"].iter().find_map(|suf| fs::read(path.with_file_name(format!("{stem}{suf}.ttf"))).ok())
}

fn icon_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// An icon glyph from the embedded Flaticon UIcons font.
fn ic(glyph: char, size: f32) -> RichText {
    RichText::new(glyph.to_string()).family(icon_family()).size(size)
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn mtime_of(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Doc {
    fn new(uid: u64) -> Self {
        Self {
            uid, text: String::new(), path: None, dirty: false, enc: Enc::Utf8, crlf: false, mtime: None,
            disk_changed: false, bookmarks: BTreeSet::new(), cache: None, scroll_to_cursor: false, last_cursor: None,
            stats: (u64::MAX, 0, 0),
        }
    }

    fn read(uid: u64, path: PathBuf) -> std::io::Result<Self> {
        let d = codec::decode(&fs::read(&path)?);
        let mut doc = Self::new(uid);
        (doc.text, doc.enc, doc.crlf, doc.mtime) = (d.text, d.enc, d.crlf, mtime_of(&path));
        doc.path = Some(path);
        Ok(doc)
    }

    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
    }

    fn lang(&self) -> Lang {
        self.path.as_deref().map_or(Lang::Plain, Lang::from_path)
    }

    fn id(&self) -> egui::Id {
        eid(("doc", self.uid))
    }

    fn pristine(&self) -> bool {
        self.path.is_none() && !self.dirty && self.text.is_empty()
    }
}

// ---------------------------------------------------------------- small UI state

#[derive(Default)]
struct Find {
    open: bool,
    replace: bool,
    focus: bool,
    query: String,
    with: String,
    case: bool,
    regex: bool,
    word: bool,
    matches: Vec<(usize, usize)>,
    key: (u64, String, bool, bool, bool),
    err: Option<String>,
    cur: usize,
}

struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    /// A folder's contents, read the first time it is opened.
    children: Option<Vec<Entry>>,
}

/// One folder level: folders first, then by name. `.git` is the only thing left out.
fn scan(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<Entry> = rd
        .flatten()
        .filter(|e| e.file_name() != ".git")
        .map(|e| {
            let path = e.path();
            Entry { name: e.file_name().to_string_lossy().into_owned(), is_dir: path.is_dir(), path, children: None }
        })
        .collect();
    v.sort_by_key(|e| (!e.is_dir, e.name.to_lowercase()));
    v
}

/// The buttons at the foot of the sidebar (and on the slim strip left when it is hidden).
fn side_buttons(ui: &mut egui::Ui, q: &mut Vec<Cmd>) {
    for c in [Cmd::Sidebar, Cmd::OpenFolder, Cmd::Find, Cmd::Palette, Cmd::Settings] {
        let glyph = if matches!(c, Cmd::Sidebar) { Some(icons::MENU_BURGER) } else { c.icon() };
        let Some(glyph) = glyph else { continue };
        let tip = c.shortcut().map_or_else(|| c.title(), |sc| format!("{}  ({})", c.title(), ui.ctx().format_shortcut(&sc)));
        if ui.add(egui::Button::new(ic(glyph, 16.0)).min_size(Vec2::splat(32.0)).frame_when_inactive(false)).on_hover_text(tip).clicked() {
            q.push(c);
        }
    }
}

/// Explorer rows: chevron and two-tone folder, or a file-type badge; rounded hover and active highlight.
fn tree(ui: &mut egui::Ui, entries: &mut [Entry], open: &mut Vec<PathBuf>, acts: &mut Vec<dialogs::TreeAct>, active: Option<&Path>, depth: usize) {
    const ROW: f32 = 28.0;
    for e in entries {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), egui::Sense::click());
        let is_dir = e.is_dir;
        let id = eid(("tree", &e.path));
        let expanded = is_dir && ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let is_active = active.is_some_and(|a| a == e.path);
        let v = ui.visuals();
        let accent = v.hyperlink_color;
        let pill = rect.shrink2(Vec2::new(2.0, 1.0));
        if is_active {
            ui.painter().rect_filled(pill, 12.0, accent.gamma_multiply(0.16));
            ui.painter().rect_filled(egui::Rect::from_min_size(pill.min + Vec2::new(0.0, 5.0), Vec2::new(3.0, pill.height() - 10.0)), 2.0, accent);
        } else if resp.hovered() {
            ui.painter().rect_filled(pill, 12.0, v.widgets.hovered.weak_bg_fill.gamma_multiply(0.6));
        }
        let guide = v.weak_text_color().gamma_multiply(0.25);
        for d in 0..depth {
            let x = rect.left() + 13.0 + d as f32 * 16.0;
            ui.painter().line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], egui::Stroke::new(1.0, guide));
        }
        let name_col = if is_active || resp.hovered() { v.strong_text_color() } else if e.name.starts_with('.') { v.weak_text_color() } else { v.text_color() };
        let x = rect.left() + 6.0 + depth as f32 * 16.0;
        let mid = egui::pos2(x + 26.0, rect.center().y);
        if is_dir {
            {
                let chevron = if expanded { icons::ANGLE_SMALL_DOWN } else { icons::ANGLE_SMALL_RIGHT };
                ui.painter().text(egui::pos2(x + 7.0, rect.center().y), egui::Align2::CENTER_CENTER, chevron, FontId::new(13.0, icon_family()), v.weak_text_color());
            }
            fileicons::folder(ui.painter(), mid, fileicons::folder_color(&e.name), expanded);
        } else {
            fileicons::file(ui.painter(), mid, &e.name);
        }
        let font = if is_active { FontId::new(13.5, bold_family()) } else { FontId::proportional(13.5) };
        ui.painter().text(egui::pos2(x + 42.0, rect.center().y), egui::Align2::LEFT_CENTER, &e.name, font, name_col);
        resp.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                acts.push(dialogs::TreeAct::Rename(e.path.clone()));
                ui.close();
            }
            if ui.button("Delete…").clicked() {
                acts.push(dialogs::TreeAct::Delete(e.path.clone()));
                ui.close();
            }
            if is_dir && ui.button("Bulk rename inside…").clicked() {
                acts.push(dialogs::TreeAct::BulkRename(e.path.clone()));
                ui.close();
            }
        });
        if resp.clicked() {
            if !is_dir {
                open.push(e.path.clone());
            } else {
                ui.ctx().data_mut(|d| d.insert_temp(id, !expanded));
            }
        }
        if expanded {
            let path = &e.path;
            tree(ui, e.children.get_or_insert_with(|| scan(path)), open, acts, active, depth + 1);
        }
    }
}

struct Diff {
    title: String,
    lines: Vec<(char, String)>,
}

enum Act {
    Enter,
    Tab,
    BackTab,
    Type(char),
}

fn byte_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(b, _)| b)
}

/// Rounder corners and softer shadows, applied on top of every theme.
/// The radius Windows 11 gives the app window; popups use it too so they match.
const WINDOW_RADIUS: u8 = 8;

fn polish(v: &mut egui::Visuals) {
    let r = egui::CornerRadius::same(12);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.window_corner_radius = egui::CornerRadius::same(WINDOW_RADIUS);
    v.menu_corner_radius = egui::CornerRadius::same(16);
    let shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(60) };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
}

fn font_files() -> Vec<(String, PathBuf)> {
    let dir = Path::new("C:\\Windows\\Fonts");
    [("Consolas", "consola.ttf"), ("Cascadia Mono", "CascadiaMono.ttf"), ("Courier New", "cour.ttf"),
     ("Lucida Console", "lucon.ttf"), ("Segoe UI", "segoeui.ttf"), ("Calibri", "calibri.ttf"), ("Arial", "arial.ttf")]
        .into_iter()
        .filter(|(_, f)| dir.join(f).exists())
        .map(|(n, f)| (n.to_string(), dir.join(f)))
        .collect()
}

// ---------------------------------------------------------------- app

struct App {
    docs: Vec<Doc>,
    active: usize,
    next_uid: u64,
    s: Settings,
    saved_s: String,
    find: Find,
    goto: Option<String>,
    palette: Option<String>,
    show_settings: bool,
    preview: bool,
    sidebar: Option<(PathBuf, Vec<Entry>)>,
    sidebar_hidden: bool,
    /// Pending "New file / New folder" prompt in the explorer: (is_folder, typed name).
    new_item: Option<(bool, String)>,
    x: dialogs::Extras,
    distraction: bool,
    status: String,
    diff: Option<Diff>,
    queue: Vec<Cmd>,
    open_queue: Vec<PathBuf>,
    focus_editor: bool,
    init: bool,
    applied_theme: Option<(Theme, Option<[u8; 3]>)>,
    applied_font: Option<String>,
    fonts: Vec<(String, PathBuf)>,
    last_title: String,
    tick: Instant,
    last_autosave: Instant,
    /// Completion cache: ((text hash, caret), the rest of the suggested word).
    suggest: ((u64, usize), Option<String>),
    /// Words from the other open tabs, rebuilt only when those tabs change.
    other_words: HashMap<String, u32>,
    other_pairs: complete::Pairs,
    other_key: (usize, usize, usize),
    fmt_open: bool,
    /// Where the current selection is on screen: (x, top, bottom). The toolbar floats next to it.
    sel_anchor: Option<(f32, f32, f32)>,
    /// The selection the formatting bar acts on. egui collapses the text box's own selection as soon as
    /// it loses focus (which clicking a toolbar button does), so we remember it ourselves.
    fmt_sel: Option<(usize, usize)>,
    bar_rect: Option<egui::Rect>,
}

impl App {
    fn new(s: Settings, args: Vec<PathBuf>) -> Self {
        let saved_s = s.to_text();
        let mut app = Self {
            docs: vec![], active: 0, next_uid: 1, s, saved_s, find: Find::default(), goto: None, palette: None,
            show_settings: false, preview: false, sidebar: None, sidebar_hidden: false, new_item: None, x: Default::default(), distraction: false, status: String::new(), diff: None,
            queue: vec![], open_queue: vec![], focus_editor: true, init: false, applied_theme: None, applied_font: None,
            fonts: font_files(), last_title: String::new(), tick: Instant::now(), last_autosave: Instant::now(),
            suggest: Default::default(), other_words: HashMap::new(), other_pairs: HashMap::new(), other_key: (usize::MAX, 0, 0), fmt_open: false, sel_anchor: None, fmt_sel: None, bar_rect: None,
        };
        // no last-session tabs: a plain launch starts on a blank page. A folder argument opens in the explorer.
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = args.into_iter().partition(|p| p.is_dir());
        if let Some(dir) = folders.into_iter().next() {
            app.sidebar = Some((dir.clone(), scan(&dir)));
        }
        for p in files {
            app.open_path(p);
        }
        app.restore_recovery();
        if app.docs.is_empty() {
            app.new_doc();
        }
        app.active = app.active.min(app.docs.len() - 1);
        app
    }

    fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    fn new_doc(&mut self) {
        self.docs.push(Doc::new(self.next_uid));
        self.next_uid += 1;
        self.active = self.docs.len() - 1;
        self.focus_editor = true;
    }

    fn open_path(&mut self, path: PathBuf) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
            self.active = i;
            self.focus_editor = true;
            return;
        }
        let uid = self.next_uid;
        let doc = match Doc::read(uid, path.clone()) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.status = format!("New file: {}", path.display());
                let mut d = Doc::new(uid);
                d.path = Some(path.clone());
                d
            }
            Err(e) => {
                self.status = format!("Open failed: {e}");
                return;
            }
        };
        self.next_uid += 1;
        if self.docs.get(self.active).is_some_and(Doc::pristine) {
            self.docs[self.active] = doc;
        } else {
            self.docs.push(doc);
            self.active = self.docs.len() - 1;
        }
        self.s.remember(path);
        self.focus_editor = true;
    }

    // ---- saving, closing, recovery

    fn save_doc(&mut self, i: usize, as_new: bool) -> bool {
        let d = &self.docs[i];
        let path = match (&d.path, as_new) {
            (Some(p), false) => {
                if d.disk_changed
                    && MessageDialog::new().set_level(MessageLevel::Warning).set_title("Scribble")
                        .set_description("This file changed on disk since you opened it. Overwrite it?")
                        .set_buttons(MessageButtons::YesNo).show() != MessageDialogResult::Yes
                {
                    return false;
                }
                p.clone()
            }
            _ => match FileDialog::new().set_file_name(d.name()).save_file() {
                Some(p) => p,
                None => return false,
            },
        };
        let (bytes, enc) = codec::encode(&d.text, d.enc, d.crlf);
        let fell_back = enc != d.enc;
        match fs::write(&path, bytes) {
            Ok(()) => {
                let d = &mut self.docs[i];
                (d.enc, d.dirty, d.disk_changed, d.mtime) = (enc, false, false, mtime_of(&path));
                d.path = Some(path.clone());
                self.s.remember(path);
                self.status = if fell_back { "Saved as UTF-8 (the text has characters Latin-1 can't hold)".into() } else { "Saved".into() };
                true
            }
            Err(e) => {
                self.status = format!("Save failed: {e}");
                false
            }
        }
    }

    /// Ask what to do about unsaved changes in one tab. false = cancelled (or the save failed).
    fn resolve_dirty(&mut self, i: usize) -> bool {
        if !self.docs[i].dirty {
            return true;
        }
        self.active = i;
        let r = MessageDialog::new().set_level(MessageLevel::Warning).set_title("Scribble")
            .set_description(format!("Save changes to {}?", self.docs[i].name()))
            .set_buttons(MessageButtons::YesNoCancel).show();
        match r {
            MessageDialogResult::Yes => self.save_doc(i, false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    fn close_tab(&mut self, i: usize) {
        if !self.resolve_dirty(i) {
            return;
        }
        if let Some(path) = self.docs.remove(i).path {
            self.x.closed.push(path);
        }
        if self.docs.is_empty() {
            self.new_doc();
        }
        self.active = self.active.min(self.docs.len() - 1);
        self.focus_editor = true;
    }

    fn recovery_dir() -> PathBuf {
        Settings::dir().join("recovery")
    }

    /// Dirty tabs are mirrored to disk so a crash or power cut doesn't lose them.
    fn write_recovery(&self) {
        let dir = Self::recovery_dir();
        let _ = fs::remove_dir_all(&dir);
        let dirty: Vec<&Doc> = self.docs.iter().filter(|d| d.dirty).collect();
        if dirty.is_empty() || fs::create_dir_all(&dir).is_err() {
            return;
        }
        for (n, d) in dirty.iter().enumerate() {
            let _ = fs::write(dir.join(format!("{n}.txt")), &d.text);
            let _ = fs::write(dir.join(format!("{n}.path")), d.path.as_ref().map_or(String::new(), |p| p.display().to_string()));
        }
    }

    fn restore_recovery(&mut self) {
        let dir = Self::recovery_dir();
        let mut n = 0;
        while let Ok(text) = fs::read_to_string(dir.join(format!("{n}.txt"))) {
            let p = fs::read_to_string(dir.join(format!("{n}.path"))).unwrap_or_default();
            let path = (!p.is_empty()).then(|| PathBuf::from(p));
            // Recovered text goes into the tab for that file (never overwrites the file itself) or a new tab.
            let i = path.as_ref().and_then(|p| self.docs.iter().position(|d| d.path.as_ref() == Some(p)));
            let i = i.unwrap_or_else(|| {
                let mut d = Doc::new(self.next_uid);
                self.next_uid += 1;
                d.path = path;
                self.docs.push(d);
                self.docs.len() - 1
            });
            self.docs[i].text = text;
            self.docs[i].dirty = true;
            self.status = "Recovered unsaved work from last time".into();
            n += 1;
        }
    }

    fn persist(&mut self, ctx: &Context) {
        let (outer, inner, max, min, full) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.inner_rect, v.maximized, v.minimized, v.fullscreen)
        });
        if min != Some(true) && full != Some(true) {
            self.s.maximized = max == Some(true);
            if !self.s.maximized {
                if let (Some(o), Some(i)) = (outer, inner) {
                    self.s.window = Some([o.min.x, o.min.y, i.width(), i.height()]);
                }
            }
        }
        let now = self.s.to_text();
        if now != self.saved_s {
            self.s.save();
            self.saved_s = now;
        }
    }

    fn reload(&mut self, i: usize) {
        let Some(path) = self.docs[i].path.clone() else { return };
        match fs::read(&path) {
            Ok(b) => {
                let (d, uid) = (codec::decode(&b), self.docs[i].uid);
                let doc = &mut self.docs[i];
                (doc.text, doc.enc, doc.crlf, doc.dirty, doc.disk_changed, doc.mtime) = (d.text, d.enc, d.crlf, false, false, mtime_of(&path));
                self.status = format!("Reloaded {}", doc.name());
                let _ = uid;
            }
            Err(e) => self.status = format!("Reload failed: {e}"),
        }
    }

    fn watch_disk(&mut self) {
        for i in 0..self.docs.len() {
            let Some(p) = self.docs[i].path.clone() else { continue };
            let now = mtime_of(&p);
            if now.is_none() || now == self.docs[i].mtime || self.docs[i].disk_changed {
                continue;
            }
            if self.docs[i].dirty {
                self.docs[i].disk_changed = true; // never overwrite unsaved typing silently
                self.status = format!("{} changed on disk. Use File > Reload from Disk to discard your edits and reload.", self.docs[i].name());
            } else {
                self.reload(i);
                self.status = format!("{} changed on disk and was reloaded", self.docs[i].name());
            }
        }
    }

    // ---- selection helpers (the cursor lives in egui's TextEdit state)

    fn sel(&self, ctx: &Context) -> (usize, usize) {
        let len = self.doc().text.chars().count();
        egui::TextEdit::load_state(ctx, self.doc().id())
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let [a, b] = r.sorted_cursors();
                (a.index.0.min(len), b.index.0.min(len))
            })
            .unwrap_or((len, len))
    }

    /// The selection formatting commands should act on: the live one while typing in the editor,
    /// the remembered one while the toolbar has focus.
    fn format_sel(&self, ctx: &Context) -> (usize, usize) {
        let live = self.sel(ctx);
        if ctx.memory(|m| m.has_focus(self.doc().id())) {
            live
        } else {
            self.fmt_sel.unwrap_or(live)
        }
    }

    fn set_sel(&mut self, ctx: &Context, a: usize, b: usize) {
        let id = self.doc().id();
        let mut st = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
        egui::TextEdit::store_state(ctx, id, st);
        self.fmt_sel = (a != b).then_some((a, b));
        self.doc_mut().scroll_to_cursor = true;
    }

    fn apply(&mut self, ctx: &Context, e: edit::Edit) {
        let d = self.doc_mut();
        d.text = e.text;
        d.dirty = true;
        self.set_sel(ctx, e.sel.0, e.sel.1);
        self.focus_editor = true;
    }

    fn splice(&mut self, ctx: &Context, a: usize, b: usize, ins: &str, caret: usize) {
        let d = self.doc_mut();
        let (ba, bb) = (byte_at(&d.text, a), byte_at(&d.text, b));
        d.text.replace_range(ba..bb, ins);
        d.dirty = true;
        self.set_sel(ctx, caret, caret);
    }

    // ---- commands

    fn run(&mut self, cmd: Cmd, ctx: &Context) {
        use Cmd::*;
        if self.split_takes(cmd) {
            return;
        }
        let sel = self.sel(ctx);
        let fsel = self.format_sel(ctx);
        let tw = self.s.tab_width;
        match cmd {
            New => self.new_doc(),
            Open => {
                if let Some(files) = FileDialog::new().pick_files() {
                    self.open_queue.extend(files);
                }
            }
            OpenFolder => {
                if let Some(dir) = FileDialog::new().pick_folder() {
                    let entries = scan(&dir);
                    self.sidebar = Some((dir, entries));
                    self.sidebar_hidden = false;
                }
            }
            Reload => {
                let i = self.active;
                let d = self.doc();
                if d.path.is_none() {
                    self.status = "Nothing to reload: this tab has no file yet".into();
                } else if !d.dirty
                    || MessageDialog::new().set_level(MessageLevel::Warning).set_title("Scribble")
                        .set_description("Discard your edits and reload the file from disk?")
                        .set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes
                {
                    self.reload(i);
                }
            }
            Save => {
                self.save_doc(self.active, false);
            }
            SaveAs => {
                self.save_doc(self.active, true);
            }
            ExportHtml => self.export_html(),
            CloseTab => self.close_tab(self.active),
            NextTab => {
                self.active = (self.active + 1) % self.docs.len();
                self.focus_editor = true;
            }
            PrevTab => {
                self.active = (self.active + self.docs.len() - 1) % self.docs.len();
                self.focus_editor = true;
            }
            Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Find | Replace => {
                self.find.open = true;
                self.find.focus = true;
                self.find.replace = cmd == Replace;
                if sel.0 != sel.1 && !self.doc().text.is_empty() {
                    let sub: String = self.doc().text.chars().skip(sel.0).take(sel.1 - sel.0).collect();
                    if !sub.contains('\n') {
                        self.find.query = sub;
                    }
                }
            }
            FindNext | FindPrev => {
                if !self.find.open {
                    self.find.open = true;
                    self.find.focus = true;
                } else {
                    self.step_match(ctx, cmd == FindNext);
                }
            }
            Goto => self.goto = Some(String::new()),
            Dup => self.apply(ctx, edit::duplicate_lines(&self.doc().text, sel)),
            DelLine => self.apply(ctx, edit::delete_lines(&self.doc().text, sel)),
            MoveUp | MoveDown => {
                if let Some(e) = edit::move_lines(&self.doc().text, sel, cmd == MoveUp) {
                    self.apply(ctx, e);
                }
            }
            Comment => {
                let prefix = self.doc().lang().comment_prefix();
                if prefix.is_empty() {
                    self.status = "This file type has no line comments".into();
                } else {
                    self.apply(ctx, edit::toggle_comment(&self.doc().text, sel, prefix));
                }
            }
            Indent => self.apply(ctx, edit::indent(&self.doc().text, sel, &" ".repeat(tw))),
            Unindent => self.apply(ctx, edit::unindent(&self.doc().text, sel, tw)),
            Trim => {
                let t = edit::trim_trailing(&self.doc().text);
                let n = sel.1.min(t.chars().count());
                self.apply(ctx, edit::Edit { text: t, sel: (n, n) });
            }
            Sort => self.apply(ctx, edit::on_selection_or_all(&self.doc().text, sel, edit::sort_lines)),
            Dedupe => self.apply(ctx, edit::on_selection_or_all(&self.doc().text, sel, edit::dedupe_lines)),
            Upper => self.apply(ctx, edit::on_selection_or_all(&self.doc().text, sel, |s| s.to_uppercase())),
            Lower => self.apply(ctx, edit::on_selection_or_all(&self.doc().text, sel, |s| s.to_lowercase())),
            Title => self.apply(ctx, edit::on_selection_or_all(&self.doc().text, sel, edit::title_case)),
            Timestamp => {
                let now = chrono::Local::now().format("%I:%M %p %m/%d/%Y").to_string();
                self.splice(ctx, sel.0, sel.1, &now, sel.0 + now.chars().count());
                self.focus_editor = true;
            }
            Wrap => self.s.wrap = !self.s.wrap,
            LineNumbers => self.s.line_numbers = !self.s.line_numbers,
            Whitespace => self.s.whitespace = !self.s.whitespace,
            CurrentLine => self.s.current_line = !self.s.current_line,
            Typewriter => self.s.typewriter = !self.s.typewriter,
            Preview => self.preview = !self.preview,
            Sidebar => {
                self.sidebar_hidden = !self.sidebar_hidden; // hiding keeps the folder, so showing it again is instant
            }
            Distraction => {
                self.distraction = !self.distraction;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.distraction));
                self.focus_editor = true;
            }
            ZoomIn => self.s.font_size = (self.s.font_size + 1.0).min(96.0),
            ZoomOut => self.s.font_size = (self.s.font_size - 1.0).max(6.0),
            ZoomReset => self.s.font_size = settings::Settings::default().font_size,
            SetTheme(t) => self.s.theme = t,
            Palette => self.palette = Some(String::new()),
            QuickOpen => self.quick_open(),
            FindInFolder => self.find_in_folder(),
            BulkRename => match &self.sidebar {
                Some((root, _)) => self.bulk_rename(root.clone()),
                None => self.status = "Open a folder first".into(),
            },
            SplitView => self.toggle_split(),
            SpellCheck => self.s.spell = !self.s.spell,
            ReopenTab => match self.x.closed.pop() {
                Some(path) => self.open_queue.push(path),
                None => self.status = "No closed tab to reopen".into(),
            },
            BookmarkToggle => {
                let line = edit::line_col(&self.doc().text, sel.0).0;
                let b = &mut self.doc_mut().bookmarks;
                if !b.remove(&line) {
                    b.insert(line);
                }
            }
            BookmarkNext => {
                let line = edit::line_col(&self.doc().text, sel.0).0;
                let b = &self.doc().bookmarks;
                if let Some(&l) = b.range(line + 1..).next().or_else(|| b.iter().next()) {
                    let at = edit::line_start(&self.doc().text, l);
                    self.set_sel(ctx, at, at);
                    self.focus_editor = true;
                } else {
                    self.status = "No bookmarks yet (Ctrl+F2 adds one)".into();
                }
            }
            Compare => {
                if let Some(p) = FileDialog::new().pick_file() {
                    match fs::read(&p) {
                        Ok(b) => {
                            let other = codec::decode(&b).text;
                            let diff = similar::TextDiff::from_lines(self.doc().text.as_str(), other.as_str());
                            let lines = diff.iter_all_changes().map(|c| {
                                let tag = match c.tag() {
                                    similar::ChangeTag::Equal => ' ',
                                    similar::ChangeTag::Delete => '-',
                                    similar::ChangeTag::Insert => '+',
                                };
                                (tag, c.value().trim_end_matches('\n').to_string())
                            });
                            self.diff = Some(Diff {
                                title: format!("{} (-)  vs  {} (+)", self.doc().name(), p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())),
                                lines: lines.collect(),
                            });
                        }
                        Err(e) => self.status = format!("Compare failed: {e}"),
                    }
                }
            }
            Settings => self.show_settings = !self.show_settings,
            Bold => self.apply(ctx, edit::toggle_wrap(&self.doc().text, fsel, "**", "**")),
            Italic => self.apply(ctx, edit::toggle_wrap(&self.doc().text, fsel, "_", "_")),
            Underline => self.apply(ctx, edit::toggle_wrap(&self.doc().text, fsel, "<u>", "</u>")),
            Strike => self.apply(ctx, edit::toggle_wrap(&self.doc().text, fsel, "~~", "~~")),
            InlineCode => self.apply(ctx, edit::toggle_wrap(&self.doc().text, fsel, "`", "`")),
            BulletList => self.apply(ctx, edit::toggle_prefix(&self.doc().text, fsel, "- ")),
            Quote => self.apply(ctx, edit::toggle_prefix(&self.doc().text, fsel, "> ")),
            ClearStyles => self.apply(ctx, edit::clear_styles(&self.doc().text, fsel)),
            Toolbar => self.s.toolbar = !self.s.toolbar,
        }
    }

    fn export_html(&mut self) {
        let d = self.doc();
        let stem = d.path.as_ref().and_then(|p| p.file_stem()).map_or("scribble".into(), |s| s.to_string_lossy().into_owned());
        let Some(out) = FileDialog::new().set_file_name(format!("{stem}.html")).add_filter("HTML", &["html"]).save_file() else { return };
        let esc = d.text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let name = d.name().replace('&', "&amp;").replace('<', "&lt;");
        let html = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{name}</title><style>body{{font:14px Consolas,monospace;margin:2em}}pre{{white-space:pre-wrap}}</style></head><body><pre>{esc}</pre></body></html>");
        self.status = match fs::write(&out, html) {
            Ok(()) => format!("Exported {}", out.display()),
            Err(e) => format!("Export failed: {e}"),
        };
    }

    // ---- find

    fn refresh_find(&mut self) {
        if !self.find.open || self.find.query.is_empty() {
            self.find.matches.clear();
            self.find.err = None;
            self.find.key.0 = u64::MAX;
            return;
        }
        let key = (hash_str(&self.docs[self.active].text), self.find.query.clone(), self.find.case, self.find.regex, self.find.word);
        if key == self.find.key {
            return;
        }
        self.find.key = key;
        match find::build(&self.find.query, self.find.case, self.find.regex, self.find.word) {
            Ok(re) => {
                self.find.matches = find::find_all(&self.doc().text, &re);
                self.find.err = None;
            }
            Err(e) => {
                self.find.matches.clear();
                self.find.err = Some(e);
            }
        }
        self.find.cur = self.find.cur.min(self.find.matches.len().saturating_sub(1));
    }

    fn step_match(&mut self, ctx: &Context, forward: bool) {
        self.refresh_find();
        let n = self.find.matches.len();
        if n == 0 {
            return;
        }
        let (from, to) = self.sel(ctx);
        let next = if forward {
            self.find.matches.iter().position(|m| m.0 >= to).unwrap_or(0)
        } else {
            self.find.matches.iter().rposition(|m| m.1 <= from).unwrap_or(n - 1)
        };
        self.find.cur = next;
        let (a, b) = self.find.matches[next];
        self.set_sel(ctx, a, b);
    }

    fn replace_one(&mut self, ctx: &Context) {
        self.refresh_find();
        let sel = self.sel(ctx);
        // Replace the match that is currently selected; otherwise just jump to the next one.
        let Some(&(a, b)) = self.find.matches.iter().find(|m| **m == sel) else {
            self.step_match(ctx, true);
            return;
        };
        let with = self.find.with.clone();
        let with = if self.find.regex {
            let re = find::build(&self.find.query, self.find.case, true, self.find.word).ok();
            let hay: String = self.doc().text.chars().skip(a).take(b - a).collect();
            re.map_or(with.clone(), |re| re.replace(&hay, with.as_str()).into_owned())
        } else {
            with
        };
        self.splice(ctx, a, b, &with, a + with.chars().count());
        self.find.key.0 = u64::MAX;
        self.refresh_find();
        self.step_match(ctx, true);
    }

    fn replace_all(&mut self, ctx: &Context) {
        let Ok(re) = find::build(&self.find.query, self.find.case, self.find.regex, self.find.word) else { return };
        let with = self.find.with.clone();
        let (text, n) = {
            let t = &self.doc().text;
            let n = find::find_all(t, &re).len();
            let out = if self.find.regex { re.replace_all(t, with.as_str()).into_owned() } else { re.replace_all(t, regex::NoExpand(&with)).into_owned() };
            (out, n)
        };
        if n > 0 {
            let caret = self.sel(ctx).1.min(text.chars().count());
            self.apply(ctx, edit::Edit { text, sel: (caret, caret) });
        }
        self.status = format!("Replaced {n} match{}", if n == 1 { "" } else { "es" });
    }

    // ---- appearance

    fn apply_theme(&mut self, ctx: &Context) {
        let key = (self.s.theme, self.s.accent);
        if self.applied_theme == Some(key) {
            return;
        }
        self.applied_theme = Some(key);
        let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        let accented = |v: &mut egui::Visuals, accent: Color32| {
            v.hyperlink_color = accent;
            v.selection.stroke.color = accent;
            v.selection.bg_fill = accent.gamma_multiply(0.38);
        };
        let (mut dark, mut light) = (egui::Visuals::dark(), egui::Visuals::light());
        for v in [&mut dark, &mut light] {
            polish(v);
            if let Some(a) = self.s.accent {
                accented(v, rgb(a));
            }
        }
        if let Some([bg, panel, text, accent]) = self.s.theme.palette() {
            // buttons, borders and popups are the panel color, a few steps lighter
            let lift = |n: u8| rgb(panel.map(|c| c.saturating_add(n)));
            dark.extreme_bg_color = rgb(bg);
            dark.panel_fill = rgb(panel);
            dark.window_fill = lift(8);
            dark.faint_bg_color = lift(8);
            dark.override_text_color = Some(rgb(text));
            dark.widgets.noninteractive.bg_stroke.color = lift(34);
            for (w, n) in [(&mut dark.widgets.inactive, 24), (&mut dark.widgets.hovered, 40)] {
                w.weak_bg_fill = lift(n);
                w.bg_fill = lift(n);
            }
            accented(&mut dark, rgb(self.s.accent.unwrap_or(accent)));
        }
        ctx.set_visuals_of(egui::Theme::Dark, dark);
        ctx.set_visuals_of(egui::Theme::Light, light);
        ctx.set_theme(match self.s.theme {
            Theme::Light => egui::ThemePreference::Light,
            Theme::System => egui::ThemePreference::System,
            _ => egui::ThemePreference::Dark,
        });
    }

    fn apply_font(&mut self, ctx: &Context) {
        if self.applied_font.as_ref() == Some(&self.s.font) {
            return;
        }
        self.applied_font = Some(self.s.font.clone());
        let mut defs = egui::FontDefinitions::default();
        let mut add = |name: &str, family: FontFamily, fonts: &[(String, PathBuf)]| {
            if let Some((n, path)) = fonts.iter().find(|(n, _)| n == name) {
                if let Ok(bytes) = fs::read(path) {
                    defs.font_data.insert(n.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                    defs.families.entry(family).or_default().insert(0, n.clone());
                }
            }
        };
        add("Segoe UI", FontFamily::Proportional, &self.fonts); // native-looking UI text on Windows
        // "Monospace" means "best available": Consolas if installed, else egui's built-in.
        let mono = if self.s.font == "Monospace" { "Consolas" } else { self.s.font.as_str() };
        add(mono, FontFamily::Monospace, &self.fonts);
        // Bold text (**bold**, headings): the bold file next to whichever font the editor uses, else the regular one.
        let editor_name = if self.s.font == "Proportional" { "Segoe UI" } else { mono };
        let bold = self.fonts.iter().find(|(n, _)| n == editor_name).and_then(|(_, p)| bold_file(p));
        let mut bold_stack = Vec::new();
        if let Some(bytes) = bold {
            defs.font_data.insert("editor-bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
            bold_stack.push("editor-bold".to_string());
        }
        let fallback = if self.s.font == "Proportional" { FontFamily::Proportional } else { FontFamily::Monospace };
        bold_stack.extend(defs.families.get(&fallback).cloned().unwrap_or_default());
        defs.families.insert(bold_family(), bold_stack);
        defs.font_data.insert("uicons".into(), Arc::new(egui::FontData::from_owned(include_bytes!("../assets/uicons.ttf").to_vec())));
        defs.families.insert(icon_family(), vec!["uicons".into()]);
        ctx.set_fonts(defs);
    }

    fn run_shortcuts(&mut self, ctx: &Context) {
        let mut binds: Vec<(KeyboardShortcut, Cmd)> = Cmd::all().into_iter().filter_map(|c| c.shortcut().map(|s| (s, c))).collect();
        // second keys for the same thing; they step aside if you give the combination to another command
        let c = Modifiers::COMMAND;
        for (sc, cmd) in [
            (KeyboardShortcut::new(c, Key::N), Cmd::New), (KeyboardShortcut::new(c, Key::F4), Cmd::CloseTab), (KeyboardShortcut::new(c, Key::Plus), Cmd::ZoomIn),
            (KeyboardShortcut::new(c, Key::PageDown), Cmd::NextTab), (KeyboardShortcut::new(c, Key::PageUp), Cmd::PrevTab),
        ] {
            if !binds.iter().any(|b| b.0 == sc) {
                binds.push((sc, cmd));
            }
        }
        // most specific (most modifiers) first so Ctrl+Shift+S beats Ctrl+S
        binds.sort_by_key(|(s, _)| std::cmp::Reverse(s.modifiers.alt as u8 + s.modifiers.shift as u8 + s.modifiers.command as u8));
        for (sc, cmd) in binds {
            if ctx.input_mut(|i| i.consume_shortcut(&sc)) {
                self.queue.push(cmd);
            }
        }
        // Ctrl+1..8 jump to that tab, Ctrl+9 to the last one
        for (n, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                self.active = if n == 8 { self.docs.len() - 1 } else { n.min(self.docs.len() - 1) };
                self.focus_editor = true;
            }
        }
    }

    /// Settings is waiting for a key press to bind to `cmd`.
    fn record_shortcut(&mut self, ctx: &Context, cmd: Cmd) {
        match keys::capture(ctx) {
            keys::Captured::Waiting => return,
            keys::Captured::Cancel => {}
            keys::Captured::Unbind => {
                self.s.keys.insert(cmd.id(), String::new());
            }
            keys::Captured::Refused => {
                self.status = "Use Ctrl or Alt with a key, or an F key".into();
                return;
            }
            keys::Captured::Bind(sc) => {
                // one combination does one thing: take it away from whoever had it
                keys::set_overrides(&self.s.keys);
                for other in Cmd::all().into_iter().filter(|o| *o != cmd && o.shortcut() == Some(sc)) {
                    self.s.keys.insert(other.id(), String::new());
                    self.status = format!("{} no longer has a shortcut", other.title());
                }
                if cmd.default_shortcut() == Some(sc) {
                    self.s.keys.remove(&cmd.id());
                } else {
                    self.s.keys.insert(cmd.id(), keys::to_text(sc));
                }
            }
        }
        self.x.recording = None;
        keys::set_overrides(&self.s.keys);
    }

    fn editor_font(&self) -> FontId {
        let fam = if self.s.font == "Proportional" { FontFamily::Proportional } else { FontFamily::Monospace };
        FontId::new(self.s.font_size, fam)
    }
}

// ---------------------------------------------------------------- UI

impl App {
    fn menu_item(ui: &mut egui::Ui, q: &mut Vec<Cmd>, c: Cmd, checked: Option<bool>) {
        let label = match checked {
            Some(on) => format!("{} {}", if on { "✔" } else { "    " }, c.title()),
            None => c.title(),
        };
        let glyph = c.icon().map_or(RichText::new("\u{2003}").size(15.0), |g| ic(g, 15.0));
        let mut b = egui::Button::new((glyph, label));
        if let Some(sc) = c.shortcut() {
            b = b.shortcut_text(ui.ctx().format_shortcut(&sc));
        }
        if ui.add(b).clicked() {
            q.push(c);
            ui.close();
        }
    }

    /// Draws the menus and returns the x position where they end.
    fn menu_bar(&mut self, ui: &mut egui::Ui) -> f32 {
        use Cmd::*;
        let (q, s, open_q) = (&mut self.queue, &self.s, &mut self.open_queue);
        let mut end = ui.min_rect().left();
        egui::MenuBar::new().ui(ui, |ui| {
            end = end.max(ui.menu_button("File", |ui| {
                for c in [New, Open, OpenFolder, QuickOpen] {
                    Self::menu_item(ui, q, c, None);
                }
                ui.menu_button("Open Recent", |ui| {
                    if s.recent.is_empty() {
                        ui.label("(nothing yet)");
                    }
                    for p in &s.recent {
                        if ui.button(p.display().to_string()).clicked() {
                            open_q.push(p.clone());
                            ui.close();
                        }
                    }
                });
                ui.separator();
                for c in [Reload, Save, SaveAs, ExportHtml, CloseTab, ReopenTab] {
                    Self::menu_item(ui, q, c, None);
                }
                ui.separator();
                Self::menu_item(ui, q, Exit, None);
            }).response.rect.right());
            end = end.max(ui.menu_button("Edit", |ui| {
                for c in [Find, Replace, FindNext, FindPrev, FindInFolder, Goto] {
                    Self::menu_item(ui, q, c, None);
                }
                ui.separator();
                for c in [Dup, DelLine, MoveUp, MoveDown, Comment, Indent, Unindent, Trim] {
                    Self::menu_item(ui, q, c, None);
                }
                ui.separator();
                for c in [Sort, Dedupe, Upper, Lower, Title, Timestamp] {
                    Self::menu_item(ui, q, c, None);
                }
            }).response.rect.right());
            end = end.max(ui.menu_button("View", |ui| {
                Self::menu_item(ui, q, Wrap, Some(s.wrap));
                Self::menu_item(ui, q, LineNumbers, Some(s.line_numbers));
                Self::menu_item(ui, q, Whitespace, Some(s.whitespace));
                Self::menu_item(ui, q, CurrentLine, Some(s.current_line));
                Self::menu_item(ui, q, Typewriter, Some(s.typewriter));
                Self::menu_item(ui, q, Toolbar, Some(s.toolbar));
                Self::menu_item(ui, q, SpellCheck, Some(s.spell));
                Self::menu_item(ui, q, SplitView, None);
                ui.separator();
                for c in [Preview, Sidebar, Distraction, ZoomIn, ZoomOut, ZoomReset] {
                    Self::menu_item(ui, q, c, None);
                }
                ui.menu_button("Theme", |ui| {
                    for t in Theme::ALL {
                        if ui.radio(s.theme == t, t.name()).clicked() {
                            q.push(SetTheme(t));
                            ui.close();
                        }
                    }
                });
            }).response.rect.right());
            end = end.max(ui.menu_button("Tools", |ui| {
                for c in [Palette, BulkRename, BookmarkToggle, BookmarkNext, Compare, Settings] {
                    Self::menu_item(ui, q, c, None);
                }
            }).response.rect.right());
        });
        end
    }

    /// One of the three window buttons: 0 = minimize, 1 = maximize/restore, 2 = close.
    fn window_button(ui: &mut egui::Ui, rect: egui::Rect, kind: u8, maximized: bool) -> bool {
        let resp = ui.interact(rect, eid(("winbtn", kind)), egui::Sense::click());
        let (hover, down) = (resp.hovered(), resp.is_pointer_button_down_on());
        let text = ui.visuals().text_color();
        if hover {
            let fill = match (kind == 2, down) {
                (true, false) => Color32::from_rgb(209, 52, 56),
                (true, true) => Color32::from_rgb(170, 40, 44),
                (false, false) => text.gamma_multiply(0.10),
                (false, true) => text.gamma_multiply(0.18),
            };
            ui.painter().rect_filled(rect.shrink2(Vec2::new(3.0, 4.0)), 7.0, fill);
        }
        let col = if hover && kind == 2 { Color32::WHITE } else { text.gamma_multiply(0.9) };
        let glyph = match kind {
            0 => icons::MINUS,
            1 if maximized => icons::COPY, // two overlapping squares = restore
            1 => icons::SQUARE,
            _ => icons::CROSS,
        };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph.to_string(), FontId::new(14.0, icon_family()), col);
        resp.on_hover_text(["Minimize", if maximized { "Restore" } else { "Maximize" }, "Close"][kind as usize]).clicked()
    }

    /// Our own title bar: app dot, menus, draggable title, window buttons. Everything sits in explicit
    /// rectangles because the menu bar claims the whole row width if left to the layout.
    fn title_bar(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let maximized = ctx.input(|i| i.viewport().maximized == Some(true));
        let title = self.last_title.clone();
        let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::hover());
        let buttons_left = row.right() - 3.0 * 46.0 - 4.0; // 4 px so Close doesn't touch the window outline

        let mut menu_end = row.left();
        let menus = egui::Rect::from_min_max(row.min, egui::pos2(buttons_left, row.bottom()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(menus).layout(egui::Layout::left_to_right(Align::Center)), |ui| {
            ui.add_space(10.0);
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
            panda::paint(ui.painter(), dot.center(), 9.0);
            ui.add_space(4.0);
            menu_end = self.menu_bar(ui);
        });

        // draggable title area between the menus and the buttons
        let drag = egui::Rect::from_min_max(egui::pos2(menu_end + 8.0, row.top()), egui::pos2(buttons_left, row.bottom()));
        if drag.width() > 20.0 {
            let resp = ui.interact(drag, eid("titledrag"), egui::Sense::click_and_drag());
            ui.painter().with_clip_rect(drag).text(drag.center(), egui::Align2::CENTER_CENTER, title, FontId::proportional(13.0), ui.visuals().text_color().gamma_multiply(0.6));
            if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
        }

        let btn = |i: f32| egui::Rect::from_min_size(egui::pos2(buttons_left + i * 46.0, row.top()), Vec2::new(46.0, 32.0));
        if Self::window_button(ui, btn(0.0), 0, maximized) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if Self::window_button(ui, btn(1.0), 1, maximized) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if Self::window_button(ui, btn(2.0), 2, maximized) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close); // goes through the unsaved-changes prompt
        }
    }

    /// Without the system frame we have to provide the resize edges ourselves.
    fn resize_edges(ctx: &Context) {
        use egui::{CursorIcon as C, ResizeDirection as D};
        let (max, full) = ctx.input(|i| (i.viewport().maximized == Some(true), i.viewport().fullscreen == Some(true)));
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        if max || full {
            return;
        }
        let (r, m) = (ctx.content_rect(), 5.0);
        let (l, rt, t, b) = (p.x < r.left() + m, p.x > r.right() - m, p.y < r.top() + m, p.y > r.bottom() - m);
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNwSe)),
            (_, true, true, _) => Some((D::NorthEast, C::ResizeNeSw)),
            (true, _, _, true) => Some((D::SouthWest, C::ResizeNeSw)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeNwSe)),
            (true, ..) => Some((D::West, C::ResizeHorizontal)),
            (_, true, ..) => Some((D::East, C::ResizeHorizontal)),
            (_, _, true, _) => Some((D::North, C::ResizeVertical)),
            (_, _, _, true) => Some((D::South, C::ResizeVertical)),
            _ => None,
        };
        if let Some((d, icon)) = dir {
            ctx.set_cursor_icon(icon);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut close = None;
        let (text_col, accent, editor_bg) = (ui.visuals().text_color(), ui.visuals().hyperlink_color, ui.visuals().extreme_bg_color);
        let tinted = self.s.theme.palette().is_some() || self.s.accent.is_some(); // tint the active tab
        egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for i in 0..self.docs.len() {
                    let d = &self.docs[i];
                    let active = i == self.active;
                    let galley = ui.painter().layout_no_wrap(d.name(), FontId::proportional(13.5), if active { if tinted { accent } else { text_col } } else { text_col.gamma_multiply(0.7) });
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 46.0, 30.0), egui::Sense::click());
                    let hover = resp.hovered();
                    let tip = d.path.as_ref().map_or("(not saved yet)".into(), |p| p.display().to_string());
                    let resp = resp.on_hover_text(tip);
                    let top_round = egui::CornerRadius { nw: 13, ne: 13, sw: 0, se: 0 };
                    if active {
                        ui.painter().rect_filled(rect, top_round, editor_bg);
                        ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0)), top_round, accent);
                    } else if hover {
                        ui.painter().rect_filled(rect, top_round, text_col.gamma_multiply(0.08));
                    }
                    ui.painter().galley(egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, if active && tinted { accent } else { text_col });
                    // close button: shows an x on the active or hovered tab, a dot for unsaved changes otherwise
                    let cr = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(18.0));
                    let cresp = ui.interact(cr, eid(("tabclose", d.uid)), egui::Sense::click());
                    if active || hover || cresp.hovered() || !d.dirty {
                        if cresp.hovered() {
                            ui.painter().rect_filled(cr, 9.0, text_col.gamma_multiply(0.15));
                        }
                        if active || hover || cresp.hovered() {
                            ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, icons::CROSS_SMALL.to_string(), FontId::new(15.0, icon_family()), text_col.gamma_multiply(0.8));
                        }
                    }
                    if d.dirty && !(active || hover || cresp.hovered()) {
                        ui.painter().circle_filled(cr.center(), 3.5, accent);
                    }
                    if cresp.clicked() || resp.middle_clicked() {
                        close = Some(i);
                    } else if resp.clicked() && !active {
                        self.active = i;
                        self.focus_editor = true;
                    }
                }
                if ui.add(egui::Button::new(ic(icons::PLUS, 15.0)).frame(false)).on_hover_text("New tab (Ctrl+N)").clicked() {
                    self.queue.push(Cmd::New);
                }
            });
        });
        if let Some(i) = close {
            self.close_tab(i);
        }
    }

    fn find_bar(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        self.refresh_find();
        ui.horizontal(|ui| {
            ui.label(ic(icons::SEARCH, 15.0));
            let r = ui.add(egui::TextEdit::singleline(&mut self.find.query).desired_width(220.0).id(eid("find_q")));
            if self.find.focus {
                r.request_focus();
                self.find.focus = false;
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if enter {
                let fwd = !ui.input(|i| i.modifiers.shift);
                self.step_match(ctx, fwd);
                r.request_focus();
            }
            ui.toggle_value(&mut self.find.case, "Aa").on_hover_text("Match case");
            ui.toggle_value(&mut self.find.regex, ".*").on_hover_text("Regular expression");
            ui.toggle_value(&mut self.find.word, "Word").on_hover_text("Whole words only");
            if ui.add(egui::Button::new(ic(icons::ANGLE_SMALL_UP, 16.0)).small()).on_hover_text("Previous match").clicked() {
                self.step_match(ctx, false);
            }
            if ui.add(egui::Button::new(ic(icons::ANGLE_SMALL_DOWN, 16.0)).small()).on_hover_text("Next match").clicked() {
                self.step_match(ctx, true);
            }
            if let Some(e) = &self.find.err {
                ui.colored_label(Color32::LIGHT_RED, e.lines().last().unwrap_or("bad pattern"));
            } else if !self.find.query.is_empty() {
                let n = self.find.matches.len();
                ui.label(if n == 0 { "no matches".into() } else { format!("{} of {n}", self.find.cur + 1) });
            }
            if ui.add(egui::Button::new(ic(icons::CROSS_SMALL, 16.0)).small()).on_hover_text("Close (Esc)").clicked() {
                self.find.open = false;
            }
        });
        if self.find.replace {
            ui.horizontal(|ui| {
                ui.label("With");
                ui.add(egui::TextEdit::singleline(&mut self.find.with).desired_width(220.0));
                if ui.button("Replace").clicked() {
                    self.replace_one(ctx);
                }
                if ui.button("Replace All").clicked() {
                    self.replace_all(ctx);
                }
            });
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let sel = self.sel(ctx);
        let d = self.doc();
        let (ln, col) = edit::line_col(&d.text, sel.1);
        let h = hash_str(&d.text);
        let stats = if d.stats.0 == h { d.stats } else { (h, d.text.chars().count(), d.text.split_whitespace().count()) };
        let (words, goal) = (stats.2, self.s.goal as usize);
        let line = format!(
            "Ln {}, Col {}  ·  {} words  ·  {} selected  ·  ~{} min read  ·  {}  ·  {}",
            ln + 1, col + 1, words, sel.1 - sel.0, words.div_ceil(200), d.enc.label(), if d.crlf { "CRLF" } else { "LF" },
        );
        let path = d.path.as_ref().map(|p| p.display().to_string());
        self.doc_mut().stats = stats;
        ui.horizontal(|ui| {
            ui.label(RichText::new(line).size(12.5).weak());
            if goal > 0 {
                ui.add(egui::ProgressBar::new((words as f32 / goal as f32).min(1.0)).desired_width(120.0).text(format!("{words}/{goal}")));
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(if self.status.is_empty() { path.unwrap_or_default() } else { self.status.clone() }).size(12.5).weak());
            });
        });
    }

    /// The suggestion for the caret, if it was computed for exactly this text and position.
    fn live_suggestion(&self, caret: usize) -> Option<String> {
        let d = self.doc();
        (self.s.autocomplete && self.suggest.0 == (hash_str(&d.text), caret)).then(|| self.suggest.1.clone()).flatten()
    }

    /// Handles Enter/Tab/Shift+Tab/bracket typing ourselves so they can be smart. Must run before the TextEdit.
    fn pre_edit(&mut self, ctx: &Context) {
        if !ctx.memory(|m| m.has_focus(self.doc().id())) {
            return;
        }
        let (ai, ac) = (self.s.auto_indent, self.s.auto_close);
        let acts: Vec<Act> = ctx.input_mut(|i| {
            let mut acts = vec![];
            if ai && i.consume_key(Modifiers::NONE, Key::Enter) {
                acts.push(Act::Enter);
            }
            if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                acts.push(Act::BackTab);
            } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                acts.push(Act::Tab);
            }
            if ac {
                i.events.retain(|e| match e {
                    Event::Text(t) if t.chars().count() == 1 && "([{\")]}".contains(t.as_str()) => {
                        acts.push(Act::Type(t.chars().next().unwrap()));
                        false
                    }
                    _ => true,
                });
            }
            acts
        });
        let tw = self.s.tab_width;
        for act in acts {
            let (a, b) = self.sel(ctx);
            let text = &self.doc().text;
            let next = text.chars().nth(b);
            match act {
                Act::Enter => {
                    let (ind, prev) = edit::indent_at(text, a);
                    let unit = " ".repeat(tw);
                    let between = matches!((prev, next), (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']')));
                    if between {
                        let ins = format!("\n{ind}{unit}\n{ind}");
                        let caret = a + 1 + ind.chars().count() + tw;
                        self.splice(ctx, a, b, &ins, caret);
                    } else {
                        let extra = if matches!(prev, Some('{' | '(' | '[')) { unit } else { String::new() };
                        let ins = format!("\n{ind}{extra}");
                        let caret = a + ins.chars().count();
                        self.splice(ctx, a, b, &ins, caret);
                    }
                }
                Act::Tab if a == b && self.live_suggestion(a).is_some() => {
                    let sfx = self.live_suggestion(a).unwrap_or_default();
                    self.splice(ctx, a, a, &sfx, a + sfx.chars().count());
                }
                Act::Tab => {
                    let multi = text.chars().skip(a).take(b - a).any(|c| c == '\n');
                    if multi {
                        let e = edit::indent(text, (a, b), &" ".repeat(tw));
                        self.apply(ctx, e);
                    } else {
                        let col = edit::line_col(text, a).1;
                        let ins = " ".repeat(tw - col % tw);
                        self.splice(ctx, a, b, &ins, a + ins.chars().count());
                    }
                }
                Act::BackTab => {
                    let e = edit::unindent(text, (a, b), tw);
                    self.apply(ctx, e);
                }
                Act::Type(c) => {
                    let prev = a.checked_sub(1).and_then(|p| text.chars().nth(p));
                    let alnum = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                    let pair = |c| match c { '(' => Some(')'), '[' => Some(']'), '{' => Some('}'), '"' => Some('"'), _ => None };
                    if a == b && next == Some(c) && ")]}\"".contains(c) {
                        self.set_sel(ctx, a + 1, a + 1); // typed over the closer that was auto-inserted
                    } else if let (true, Some(close)) = (a == b, pair(c)) {
                        let quote = c == '"';
                        let ok = if quote { !alnum(prev) && !alnum(next) } else { next.is_none_or(|n| n.is_whitespace() || ")]}".contains(n)) };
                        let ins = if ok { format!("{c}{close}") } else { c.to_string() };
                        self.splice(ctx, a, b, &ins, a + 1);
                    } else {
                        self.splice(ctx, a, b, &c.to_string(), a + 1);
                    }
                }
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let id = self.doc().id();
        if self.focus_editor {
            ctx.memory_mut(|m| m.request_focus(id));
            self.focus_editor = false;
        }
        self.pre_edit(ctx);

        // The formatting bar only exists while text is selected (and stays while you use it).
        if ctx.memory(|m| m.has_focus(id)) {
            let sel = self.sel(ctx);
            self.fmt_sel = (sel.0 != sel.1).then_some(sel);
        }
        let has_sel = self.fmt_sel.is_some();
        let pointer_on_bar = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| self.bar_rect.is_some_and(|r| r.contains(p)));
        if self.s.toolbar && !self.distraction && has_sel && (ctx.memory(|m| m.has_focus(id)) || pointer_on_bar || self.fmt_open) {
            if let Some(anchor) = self.sel_anchor {
                self.format_toolbar(ctx, anchor);
            }
        } else {
            self.fmt_open = false;
            self.bar_rect = None;
        }
        let (wrap, numbers, ws, cur_line, typewriter) = (self.s.wrap, self.s.line_numbers, self.s.whitespace, self.s.current_line, self.s.typewriter);
        let font = self.editor_font();
        let lh = font.size * self.s.line_spacing;
        let dark = ui.visuals().dark_mode;
        let plain = self.s.text_color.map_or(ui.visuals().text_color(), |[r, g, b]| Color32::from_rgb(r, g, b));
        let lang = self.doc().lang();
        let fam = font.family == FontFamily::Monospace;
        let avail = ui.available_size();
        let n_lines = self.doc().text.bytes().filter(|&b| b == b'\n').count() + 1;
        // The gutter keeps a fixed size: zooming (Ctrl+wheel) only scales the text itself.
        const NUM_SIZE: f32 = 13.0;
        let gutter_w = if numbers { (n_lines.to_string().len().max(3) as f32) * NUM_SIZE * 0.62 + 26.0 } else { 0.0 };
        let text_w = (avail.x - gutter_w - 16.0).max(100.0);
        let find_matches: Vec<(usize, usize)> = if self.find.open { self.find.matches.clone() } else { vec![] };
        let find_cur = self.find.cur;
        let misses = self.spelling();
        let mut fix: Option<(usize, usize, Option<String>)> = None;
        let mut spell_pop = self.x.spell_pop.take();
        let speller = self.x.speller.take();
        let accent = ui.visuals().selection.bg_fill;

        let others_key = (self.docs.len(), self.active, self.docs.iter().enumerate().filter(|(i, _)| *i != self.active).map(|(_, d)| d.text.len()).sum());
        if others_key != self.other_key {
            self.other_key = others_key;
            self.other_words.clear();
            self.other_pairs.clear();
            for (i, d) in self.docs.iter().enumerate().filter(|(i, _)| *i != self.active) {
                let _ = i;
                for (w, n) in complete::words(&d.text) {
                    *self.other_words.entry(w).or_insert(0) += n;
                }
                for (k, n) in complete::pairs(&d.text) {
                    *self.other_pairs.entry(k).or_insert(0) += n;
                }
            }
        }
        let mut anchor = self.sel_anchor;
        let mut sug = std::mem::take(&mut self.suggest);
        let (ac_on, others, others_pairs) = (self.s.autocomplete, &self.other_words, &self.other_pairs);
        let focused = ctx.memory(|m| m.has_focus(id));
        let spacing = self.s.line_spacing;
        // Marks show only where the caret/selection is; the layouter works in bytes.
        let reveal = if matches!(lang, Lang::Plain | Lang::Markdown) {
            let (a, b) = self.sel(ctx);
            let t = &self.docs[self.active].text;
            let byte = |c: usize| t.char_indices().nth(c).map_or(t.len(), |(i, _)| i);
            (byte(a.min(b)), byte(a.max(b)))
        } else {
            (0, 0)
        };
        let doc = &mut self.docs[self.active];
        let Doc { text, cache, dirty, bookmarks, scroll_to_cursor, last_cursor, .. } = doc;
        let area = if wrap { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
        area.auto_shrink(false).id_salt(("scroll", id)).show(ui, |ui| {
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_w: f32| -> Arc<egui::Galley> {
                let t = buf.as_str();
                let ww = if wrap { wrap_w } else { f32::INFINITY };
                let key: LayoutKey = (hash_str(t), ww.to_bits(), font.size.to_bits(), lh.to_bits(), dark, fam, lang, plain.to_array(), reveal);
                if let Some((k, g)) = cache.as_ref() {
                    if *k == key {
                        return g.clone();
                    }
                }
                let job = dialogs::editor_job(t, lang, font.clone(), lh, ww, dark, plain, spacing, reveal);
                let g = ui.painter().layout_job(job);
                *cache = Some((key, g.clone()));
                g
            };
            let origin = ui.cursor().min;
            ui.spacing_mut().item_spacing.x = 0.0;
            let out = ui
                .horizontal_top(|ui| {
                    ui.add_space(gutter_w);
                    egui::TextEdit::multiline(text)
                        .id(id)
                        .font(font.clone())
                        .frame(egui::Frame::NONE)
                        .desired_width(text_w)
                        .min_size(Vec2::new(text_w, (avail.y - 8.0).max(50.0)))
                        .lock_focus(true)
                        .hint_text(RichText::new("Start typing, or press Ctrl+O to open a file").weak())
                        .layouter(&mut layouter)
                        .show(ui)
                })
                .inner;
            if out.response.changed() {
                *dirty = true;
            }
            let (galley, gp) = (&out.galley, out.galley_pos);
            let clip = ui.clip_rect();
            let painter = ui.painter();
            let right = clip.right();

            // current line highlight
            let cursor = out.cursor_range.map(|r| r.primary);
            if let (true, Some(c)) = (cur_line, cursor) {
                let r = galley.pos_from_cursor(c);
                let band = egui::Rect::from_min_max(egui::pos2(gp.x, gp.y + r.top()), egui::pos2(right, gp.y + r.bottom()));
                painter.rect_filled(band, 0.0, Color32::from_white_alpha(if dark { 10 } else { 0 }).gamma_multiply(1.0));
                if !dark {
                    painter.rect_filled(band, 0.0, Color32::from_black_alpha(10));
                }
            }

            // find matches (only the ones in view)
            if !find_matches.is_empty() {
                let top = galley.cursor_from_pos(Vec2::new(0.0, clip.top() - gp.y)).index.0;
                let bot = galley.cursor_from_pos(Vec2::new(0.0, clip.bottom() - gp.y)).index.0;
                for (n, &(a, b)) in find_matches.iter().enumerate() {
                    if b < top || a > bot {
                        continue;
                    }
                    let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
                    let x2 = if (ra.top() - rb.top()).abs() < 1.0 { rb.left() } else { galley.rect.right() };
                    let r = egui::Rect::from_min_max(egui::pos2(gp.x + ra.left(), gp.y + ra.top()), egui::pos2(gp.x + x2.max(ra.left() + 3.0), gp.y + ra.bottom()));
                    let col = if n == find_cur { Color32::from_rgba_unmultiplied(255, 170, 0, 110) } else { Color32::from_rgba_unmultiplied(255, 220, 0, 60) };
                    painter.rect_filled(r, 2.0, col);
                }
            }

            // misspelled words (not the one still being typed)
            if !misses.is_empty() {
                let typing = out.cursor_range.filter(|r| r.is_empty() && focused).map(|r| r.primary.index.0);
                let top = galley.cursor_from_pos(Vec2::new(0.0, clip.top() - gp.y)).index.0;
                let bot = galley.cursor_from_pos(Vec2::new(0.0, clip.bottom() - gp.y)).index.0;
                for &(a, b) in misses.iter().filter(|&&(a, b)| b >= top && a <= bot && typing != Some(b)) {
                    let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
                    if (ra.top() - rb.top()).abs() < 1.0 {
                        dialogs::squiggle(painter, gp.x + ra.left(), gp.x + rb.left(), gp.y + ra.bottom() - 1.0);
                    }
                }
            }
            // hovering a misspelled word highlights it and offers the fix
            let (pointer, pressing) = ui.ctx().input(|i| (i.pointer.hover_pos().filter(|_| !out.response.changed()), i.pointer.any_down()));
            let word_rect = |a: usize, b: usize| {
                let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
                ((ra.top() - rb.top()).abs() < 1.0).then(|| egui::Rect::from_min_max(gp + Vec2::new(ra.left(), ra.top()), gp + Vec2::new(rb.left(), ra.bottom())))
            };
            // stay open while the pointer is on the word, the popup, or the little gap between them
            let held = spell_pop.as_ref().is_some_and(|s| {
                misses.contains(&(s.a, s.b)) && pointer.is_some_and(|p| s.area.expand(6.0).contains(p) || word_rect(s.a, s.b).is_some_and(|r| r.expand(5.0).contains(p)))
            });
            if !held {
                // not while dragging out a selection
                spell_pop = pointer.filter(|p| !pressing && out.response.hovered() && clip.contains(*p)).and_then(|p| {
                    let &(a, b) = misses.iter().find(|&&(a, b)| word_rect(a, b).is_some_and(|r| r.contains(p)))?;
                    let word: String = text.chars().skip(a).take(b - a).collect();
                    let words = speller.as_ref().and_then(|s| s.as_ref()).map_or(vec![], |s| s.suggest(&word));
                    Some(dialogs::SpellPopup { a, b, words, area: egui::Rect::NOTHING })
                });
            }
            if let Some(pop) = &mut spell_pop {
                match word_rect(pop.a, pop.b) {
                    Some(r) if misses.contains(&(pop.a, pop.b)) => {
                        if let Some(with) = dialogs::spell_popup(ui, r, pop) {
                            fix = Some((pop.a, pop.b, with));
                        }
                    }
                    _ => spell_pop = None,
                }
            }

            // whitespace marks
            if ws {
                let dim = plain.gamma_multiply(0.35);
                for pr in &galley.rows {
                    let y = gp.y + pr.pos.y;
                    if y + pr.size.y < clip.top() || y > clip.bottom() {
                        continue;
                    }
                    for g in &pr.glyphs {
                        let x = gp.x + pr.pos.x + g.pos.x;
                        match g.chr {
                            ' ' => { painter.circle_filled(egui::pos2(x + g.advance_width / 2.0, y + pr.size.y / 2.0), 1.3, dim); }
                            '\t' => { painter.text(egui::pos2(x, y + pr.size.y / 2.0), egui::Align2::LEFT_CENTER, "→", font.clone(), dim); }
                            _ => {}
                        }
                    }
                }
            }

            // gutter: line numbers and bookmarks
            if numbers {
                let x = origin.x + gutter_w - 4.0;
                painter.line_segment([egui::pos2(x, clip.top()), egui::pos2(x, clip.bottom())], egui::Stroke::new(1.0, plain.gamma_multiply(0.12)));
                let (mut line, mut new_line) = (0usize, true);
                let num_font = FontId::new(NUM_SIZE, FontFamily::Monospace);
                let dim = plain.gamma_multiply(0.5);
                for pr in &galley.rows {
                    if new_line {
                        line += 1;
                        let y = gp.y + pr.pos.y;
                        if y + pr.size.y >= clip.top() && y <= clip.bottom() {
                            painter.text(egui::pos2(origin.x + gutter_w - 10.0, y + pr.size.y / 2.0), egui::Align2::RIGHT_CENTER, line, num_font.clone(), dim);
                            if bookmarks.contains(&(line - 1)) {
                                painter.circle_filled(egui::pos2(origin.x + 7.0, y + pr.size.y / 2.0), 3.5, accent);
                            }
                        }
                    }
                    new_line = pr.ends_with_newline;
                }
            }

            // where the selection is on screen, for the floating formatting bar
            if let Some(r) = out.cursor_range.filter(|r| !r.is_empty()) {
                let [lo, hi] = r.sorted_cursors();
                let (ra, rb) = (galley.pos_from_cursor(lo), galley.pos_from_cursor(hi));
                let x = if (ra.top() - rb.top()).abs() < 1.0 { gp.x + (ra.left() + rb.left()) / 2.0 } else { gp.x + ra.left() };
                anchor = Some((x, gp.y + ra.top(), gp.y + rb.bottom()));
            }

            // autocomplete: dim ghost text after the caret, Tab accepts it
            if let (true, true, Some(c)) = (ac_on && focused, out.cursor_range.is_some_and(|r| r.is_empty()), cursor) {
                let key = (hash_str(text), c.index.0);
                if sug.0 != key {
                    let word = complete::prefix_at(text, key.1).and_then(|p| complete::suggest(&p, text, others));
                    // no word being typed? then guess the next one, right after a space
                    let guess = word.or_else(|| complete::context_at(text, key.1).and_then(|w| complete::next_word(&w, text, others_pairs)));
                    sug = (key, guess);
                }
                if let Some(sfx) = &sug.1 {
                    let r = galley.pos_from_cursor(c);
                    painter.text(egui::pos2(gp.x + r.left(), gp.y + r.center().y), egui::Align2::LEFT_CENTER, sfx, font.clone(), plain.gamma_multiply(0.4));
                }
            } else {
                sug = Default::default();
            }

            // keep the caret in view after programmatic moves; typewriter mode keeps it centered
            let at = cursor.map(|c| c.index.0);
            if let Some(c) = cursor {
                let moved = *last_cursor != at;
                if *scroll_to_cursor || (typewriter && moved) {
                    let r = galley.pos_from_cursor(c).translate(gp.to_vec2());
                    ui.scroll_to_rect(r, Some(Align::Center));
                    *scroll_to_cursor = false;
                }
            }
            *last_cursor = at;
        });
        self.suggest = sug;
        self.x.speller = speller;
        self.x.spell_pop = spell_pop;
        if let Some((a, b, with)) = fix {
            self.fix_spelling(ctx, a, b, with);
        }
        self.sel_anchor = anchor;
    }

    /// The floating formatting bar (Markdown marks) and the Aa panel (style, typeface, size, color).
    fn format_toolbar(&mut self, ctx: &Context, anchor: (f32, f32, f32)) {
        // Above the selection when there's room, otherwise just below it; kept inside the window.
        let screen = ctx.content_rect();
        let (x, sel_top, sel_bottom) = anchor;
        let x = x.clamp(screen.left() + 200.0, (screen.right() - 200.0).max(screen.left() + 200.0));
        let above = sel_top - 56.0 > screen.top() + 90.0;
        let (pivot, top) = if above { (egui::Align2::CENTER_BOTTOM, egui::pos2(x, sel_top - 8.0)) } else { (egui::Align2::CENTER_TOP, egui::pos2(x, sel_bottom + 8.0)) };
        let vis = ctx.global_style().visuals.clone();
        let (fill, edge) = if vis.dark_mode { (Color32::from_rgb(24, 24, 28), Color32::from_gray(58)) } else { (Color32::WHITE, Color32::from_gray(205)) };
        let text_col = vis.text_color();
        let card = |fill: Color32, margin: i8| {
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, edge))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::same(margin))
                .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(80) })
        };
        let mut run: Option<Cmd> = None;
        let open = self.fmt_open;
        let swatch_now = self.s.text_color.map_or(text_col, |[r, g, b]| Color32::from_rgb(r, g, b));
        let mut toggle_panel = false;

        let bar = egui::Area::new(eid("fmtbar")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(top).show(ctx, |ui| {
            card(fill, 4).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let btn = |ui: &mut egui::Ui, g: char, tip: &str, on: bool| {
                        ui.add(egui::Button::new(ic(g, 17.0)).min_size(Vec2::new(32.0, 30.0)).frame_when_inactive(false).selected(on)).on_hover_text(tip).clicked()
                    };
                    toggle_panel |= btn(ui, icons::TEXT, "Style, typeface, size and color", open);
                    ui.separator();
                    for (g, c, tip) in [
                        (icons::BOLD, Cmd::Bold, "Bold (Ctrl+B)"), (icons::ITALIC, Cmd::Italic, "Italic (Ctrl+I)"),
                        (icons::UNDERLINE, Cmd::Underline, "Underline (Ctrl+U)"), (icons::STRIKETHROUGH, Cmd::Strike, "Strikethrough (Ctrl+Shift+X)"),
                        (icons::BRACKETS_CURLY, Cmd::InlineCode, "Inline code (Ctrl+E)"),
                    ] {
                        if btn(ui, g, tip, false) {
                            run = Some(c);
                        }
                    }
                    ui.separator();
                    for (g, c, tip) in [(icons::LIST, Cmd::BulletList, "Bullet list (Ctrl+Shift+L)"), (icons::QUOTE_RIGHT, Cmd::Quote, "Quote (Ctrl+Shift+Q)")] {
                        if btn(ui, g, tip, false) {
                            run = Some(c);
                        }
                    }
                    ui.separator();
                    // the colored dot shows the current text color and opens the same panel
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                    ui.painter().circle_filled(r.center(), 7.5, swatch_now);
                    ui.painter().circle_stroke(r.center(), 9.5, egui::Stroke::new(1.0, text_col.gamma_multiply(0.4)));
                    toggle_panel |= resp.on_hover_text("Text color").clicked();
                    ui.separator();
                    if btn(ui, icons::ERASER, "Clear styles (Ctrl+\\)", false) {
                        run = Some(Cmd::ClearStyles);
                    }
                });
            });
        });
        let bar_rect = bar.response.rect;
        self.bar_rect = Some(bar_rect);

        let mut panel_rect = None;
        if self.fmt_open {
            let fonts: Vec<String> = ["Monospace", "Proportional"].into_iter().map(String::from).chain(self.fonts.iter().map(|f| f.0.clone())).collect();
            let sel = self.format_sel(ctx);
            let line = self.doc().text.split('\n').nth(edit::line_col(&self.doc().text, sel.0).0).unwrap_or("").to_string();
            let current = ["### ", "## ", "# ", "> "].iter().find(|p| line.starts_with(**p)).map_or("Base Paragraph", |p| match *p {
                "# " => "Heading 1", "## " => "Heading 2", "### " => "Heading 3", _ => "Quote",
            });
            let mut chosen: Option<&'static str> = None;
            let mut font = self.s.font.clone();
            let mut size = self.s.font_size;
            let mut color = self.s.text_color;
            // With text selected, size and color style just that text; with nothing selected they set the default.
            let picked = sel.0 != sel.1;
            let mut spans: Vec<(&str, Option<String>)> = Vec::new();
            // the panel opens on the far side of the bar from the selection so it never covers it
            let panel_above = above && bar_rect.top() - 290.0 > screen.top();
            let (panel_pivot, panel_pos) = if panel_above {
                (egui::Align2::CENTER_BOTTOM, egui::pos2(bar_rect.center().x, bar_rect.top() - 8.0))
            } else {
                (egui::Align2::CENTER_TOP, egui::pos2(bar_rect.center().x, bar_rect.bottom() + 8.0))
            };
            let panel = egui::Area::new(eid("fmtpanel")).order(egui::Order::Foreground).pivot(panel_pivot)
                .fixed_pos(panel_pos).show(ctx, |ui| {
                    card(fill, 14).show(ui, |ui| {
                        ui.set_width(268.0);
                        let label = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).size(12.0).color(text_col.gamma_multiply(0.55)));
                        label(ui, "Style");
                        egui::ComboBox::from_id_salt("fmt_style").selected_text(current).width(268.0).show_ui(ui, |ui| {
                            for (name, prefix) in [("Base Paragraph", ""), ("Heading 1", "# "), ("Heading 2", "## "), ("Heading 3", "### "), ("Quote", "> ")] {
                                if ui.selectable_label(name == current, name).clicked() {
                                    chosen = Some(prefix);
                                }
                            }
                        });
                        ui.add_space(8.0);
                        label(ui, "Typeface");
                        egui::ComboBox::from_id_salt("fmt_font").selected_text(font.clone()).width(268.0).show_ui(ui, |ui| {
                            for f in &fonts {
                                ui.selectable_value(&mut font, f.clone(), f);
                            }
                        });
                        ui.add_space(8.0);
                        label(ui, "Text size");
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for sz in [10, 12, 14, 16, 18, 20, 24, 32] {
                                if ui.add(egui::Button::new(sz.to_string()).min_size(Vec2::new(30.0, 26.0)).frame_when_inactive(false).selected(size.round() as i32 == sz)).clicked() {
                                    if picked { spans.push(("font-size", Some(format!("{sz}px")))) } else { size = sz as f32 }
                                }
                            }
                        });
                        ui.add_space(8.0);
                        label(ui, "Color");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let swatches: [Option<[u8; 3]>; 7] = [None, Some([240, 70, 60]), Some([250, 140, 40]), Some([250, 200, 40]), Some([40, 210, 170]), Some([40, 160, 250]), Some([130, 110, 240])];
                            for sw in swatches {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                                match sw {
                                    None => {
                                        ui.painter().circle_stroke(r.center(), 8.5, egui::Stroke::new(1.5, text_col));
                                        ui.painter().line_segment([r.center() + Vec2::new(-6.0, 6.0), r.center() + Vec2::new(6.0, -6.0)], egui::Stroke::new(1.5, text_col));
                                    }
                                    Some([cr, cg, cb]) => { ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(cr, cg, cb)); }
                                }
                                if color == sw {
                                    ui.painter().circle_stroke(r.center(), 11.5, egui::Stroke::new(1.5, text_col));
                                }
                                if resp.on_hover_text(if sw.is_none() { "Theme default" } else { "Text color" }).clicked() {
                                    if picked { spans.push(("color", sw.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")))) } else { color = sw }
                                }
                            }
                            let mut c = color.unwrap_or([text_col.r(), text_col.g(), text_col.b()]);
                            if ui.color_edit_button_srgb(&mut c).on_hover_text("Custom color").changed() {
                                if picked { spans.push(("color", Some(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])))) } else { color = Some(c) }
                            }
                        });
                    });
                });
            panel_rect = Some(panel.response.rect);
            if let Some(prefix) = chosen {
                let e = edit::set_line_style(&self.doc().text, sel, prefix);
                self.apply(ctx, e);
                self.focus_editor = false; // keep the panel usable; click the text to resume typing
            }
            (self.s.font, self.s.font_size, self.s.text_color) = (font, size, color);
            let mut cur = sel;
            for (prop, val) in spans {
                let e = edit::set_span(&self.doc().text, cur, prop, val.as_deref());
                cur = e.sel;
                self.apply(ctx, e);
                self.focus_editor = false;
            }
        }

        if let Some(c) = run {
            self.queue.push(c);
            self.focus_editor = true;
            ctx.request_repaint();
        }
        if toggle_panel {
            self.fmt_open = !self.fmt_open;
        } else if self.fmt_open && ctx.input(|i| i.pointer.primary_clicked()) {
            // A click on the main window (not on our floating bar, panel or their dropdowns) closes the panel.
            let on_window = ctx.input(|i| i.pointer.interact_pos()).and_then(|p| ctx.layer_id_at(p)).is_none_or(|l| matches!(l.order, egui::Order::Background | egui::Order::Middle));
            if on_window && panel_rect.is_none_or(|r| !ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| r.contains(p))) {
                self.fmt_open = false;
            }
        }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Preview");
        ui.label(RichText::new("basic Markdown: headings, lists, quotes, code").weak());
        ui.separator();
        egui::ScrollArea::vertical().id_salt("preview").show(ui, |ui| {
            let mut code = false;
            for line in self.docs[self.active].text.lines() {
                let t = line.trim_end();
                if t.trim_start().starts_with("```") {
                    code = !code;
                } else if code {
                    ui.label(RichText::new(t).monospace());
                } else if let Some(h) = t.strip_prefix("### ") {
                    ui.label(RichText::new(h).size(17.0).strong());
                } else if let Some(h) = t.strip_prefix("## ") {
                    ui.label(RichText::new(h).size(20.0).strong());
                } else if let Some(h) = t.strip_prefix("# ") {
                    ui.label(RichText::new(h).size(26.0).strong());
                } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                    ui.label(format!("  •  {b}"));
                } else if let Some(q) = t.strip_prefix("> ") {
                    ui.label(RichText::new(q).italics().weak());
                } else if t == "---" {
                    ui.separator();
                } else if t.is_empty() {
                    ui.add_space(6.0);
                } else {
                    ui.label(t);
                }
            }
        });
    }

    /// The explorer's "New file / New folder" name prompt. Creates inside the open folder, then re-reads it.
    fn new_item_window(&mut self, ctx: &Context) {
        let Some((is_dir, mut name)) = self.new_item.take() else { return };
        let (mut keep, mut create) = (true, false);
        egui::Window::new(if is_dir { "New folder" } else { "New file" }).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("name").desired_width(240.0));
            r.request_focus();
            create = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                create |= ui.button("Create").clicked();
                keep = !(ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)));
            });
        });
        if !create {
            self.new_item = keep.then_some((is_dir, name));
            return;
        }
        let Some((root, _)) = &self.sidebar else { return };
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\\']) || name == ".." || name == "." {
            self.status = "Names can't be empty or contain slashes".into();
            return;
        }
        let path = root.join(name);
        let made = if path.exists() { Err(std::io::Error::other("already exists")) } else if is_dir { fs::create_dir(&path) } else { fs::File::create(&path).map(|_| ()) };
        match made {
            Ok(()) => {
                self.sidebar = Some((root.clone(), scan(root)));
                if !is_dir {
                    self.open_queue.push(path);
                }
            }
            Err(e) => self.status = format!("Couldn't create {name}: {e}"),
        }
    }

    fn windows(&mut self, ctx: &Context) {
        if let Some(mut q) = self.goto.take() {
            let mut keep = true;
            egui::Window::new("Go to line").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("line number"));
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if let Ok(n) = q.trim().parse::<usize>() {
                        let at = edit::line_start(&self.docs[self.active].text, n.saturating_sub(1));
                        self.set_sel(ctx, at, at);
                        self.focus_editor = true;
                    }
                    keep = false;
                }
            });
            if keep {
                self.goto = Some(q);
            }
        }
        if let Some(mut q) = self.palette.take() {
            let mut keep = true;
            let needle = q.to_lowercase();
            let hits: Vec<Cmd> = Cmd::all().into_iter().filter(|c| c.title().to_lowercase().contains(&needle)).take(12).collect();
            egui::Window::new("Command Palette").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 60.0]).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text("type a command...").desired_width(360.0));
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if let Some(c) = hits.first() {
                        self.queue.push(*c);
                    }
                    keep = false;
                }
                for c in &hits {
                    let mut b = egui::Button::new(c.title()).frame(false).min_size(Vec2::new(360.0, 0.0));
                    if let Some(sc) = c.shortcut() {
                        b = b.shortcut_text(ctx.format_shortcut(&sc));
                    }
                    if ui.add(b).clicked() {
                        self.queue.push(*c);
                        keep = false;
                    }
                }
            });
            if keep {
                self.palette = Some(q);
            }
        }
        if self.show_settings {
            let mut open = true;
            egui::Window::new("Settings").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| settings_ui::show(ui, &mut self.s, &self.fonts, &mut self.x.recording));
            self.show_settings = open;
        }
        if self.diff.is_some() {
            let mut open = true;
            let d = self.diff.as_ref().unwrap();
            egui::Window::new(format!("Compare: {}", d.title)).open(&mut open).default_size([640.0, 420.0]).show(ctx, |ui| {
                if d.lines.iter().all(|l| l.0 == ' ') {
                    ui.label("The files are identical.");
                }
                egui::ScrollArea::both().show(ui, |ui| {
                    for (tag, line) in &d.lines {
                        let (fg, bg) = match tag {
                            '-' => (Color32::from_rgb(255, 140, 140), Color32::from_rgba_unmultiplied(200, 40, 40, 40)),
                            '+' => (Color32::from_rgb(120, 220, 120), Color32::from_rgba_unmultiplied(40, 170, 40, 40)),
                            _ => (ui.visuals().text_color(), Color32::TRANSPARENT),
                        };
                        ui.label(RichText::new(format!("{tag} {line}")).monospace().color(fg).background_color(bg));
                    }
                });
            });
            if !open {
                self.diff = None;
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.init {
            self.init = true;
            ctx.options_mut(|o| o.zoom_with_keyboard = false); // we zoom the editor font, not the whole UI
            ctx.all_styles_mut(|st| {
                st.spacing.item_spacing = Vec2::new(8.0, 6.0);
                st.spacing.button_padding = Vec2::new(9.0, 4.0);
                st.spacing.menu_margin = egui::Margin::same(6);
                for (ts, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 12.0), (egui::TextStyle::Heading, 20.0)] {
                    if let Some(f) = st.text_styles.get_mut(&ts) {
                        f.size = size;
                    }
                }
            });
        }
        self.apply_theme(&ctx);
        self.apply_font(&ctx);

        keys::set_overrides(&self.s.keys);
        if !self.show_settings {
            self.x.recording = None;
        }
        match self.x.recording {
            Some(cmd) => self.record_shortcut(&ctx, cmd),
            None => self.run_shortcuts(&ctx),
        }
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            self.s.font_size = (self.s.font_size * zoom).clamp(6.0, 96.0);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.close_dialogs() {}
            else if self.palette.is_some() { self.palette = None }
            else if self.goto.is_some() { self.goto = None }
            else if self.find.open { self.find.open = false; self.focus_editor = true }
            else if self.distraction { self.queue.push(Cmd::Distraction) }
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.open_queue.push(f.path().to_path_buf());
        }

        for p in std::mem::take(&mut self.open_queue) {
            self.open_path(p);
        }
        self.apply_jump(&ctx);
        for c in std::mem::take(&mut self.queue) {
            self.run(c, &ctx);
        }

        // Closing the window: walk every unsaved tab, not just the visible one.
        let mut closing = false;
        if ctx.input(|i| i.viewport().close_requested()) {
            let ok = (0..self.docs.len()).all(|i| self.resolve_dirty(i));
            if ok {
                closing = true;
                self.persist(&ctx);
                let _ = fs::remove_dir_all(Self::recovery_dir());
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        // once-a-second housekeeping
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.tick.elapsed() >= Duration::from_secs(1) {
            self.tick = Instant::now();
            self.watch_disk();
            self.persist(&ctx);
        }
        // Not while closing: a tab the user chose to discard must not be written back to recovery.
        if !closing && self.last_autosave.elapsed() >= Duration::from_secs(15) {
            self.last_autosave = Instant::now();
            self.write_recovery();
        }

        let title = format!("{}{} - Scribble", self.doc().name(), if self.doc().dirty { "*" } else { "" });
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        if !self.distraction {
            egui::Panel::top("titlebar")
                .frame(egui::Frame::new().fill(ui.visuals().panel_fill))
                .show(ui, |ui| self.title_bar(ui, &ctx));
            egui::Panel::top("tabs").show(ui, |ui| self.tab_bar(ui));
            if self.find.open {
                egui::Panel::top("find").show(ui, |ui| self.find_bar(ui, &ctx));
            }
            egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui, &ctx));
            // The explorer is always there; each launch it starts empty until a folder is picked.
            if !self.sidebar_hidden {
                let mut open = vec![];
                let active = self.docs[self.active].path.as_deref();
                let (mut want_new, mut pick) = (None, false);
                let mut pressed = vec![];
                let mut acts = vec![];
                let mut empty: Vec<Entry> = vec![];
                let (root, entries) = match &mut self.sidebar {
                    Some((r, e)) => (Some(&*r), e),
                    None => (None, &mut empty),
                };
                egui::Panel::left("sidebar").default_size(250.0).show(ui, |ui| {
                    egui::Panel::bottom("side_buttons").show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| side_buttons(ui, &mut pressed));
                        ui.add_space(2.0);
                    });
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(10.0);
                    let root_id = eid("tree_root_open");
                    let shown = ui.ctx().data(|d| d.get_temp::<bool>(root_id)).unwrap_or(true);
                    ui.horizontal(|ui| {
                        let name = root.map_or("NO FOLDER".into(), |r| r.file_name().map_or("FOLDER".into(), |n| n.to_string_lossy().to_uppercase()));
                        let chev = if shown { icons::ANGLE_SMALL_DOWN } else { icons::ANGLE_SMALL_RIGHT };
                        let arrow = ui.add(egui::Label::new(ic(chev, 13.0).color(ui.visuals().hyperlink_color)).sense(egui::Sense::click()));
                        ui.add_space(6.0);
                        let head = ui.add(egui::Label::new(RichText::new(name).size(12.0).strong().color(ui.visuals().hyperlink_color)).sense(egui::Sense::click()));
                        if arrow.clicked() || head.clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(root_id, !shown));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.menu_button(ic(icons::PLUS, 16.0).color(ui.visuals().hyperlink_color), |ui| {
                                if root.is_some() && ui.button("New file").clicked() {
                                    want_new = Some(false);
                                    ui.close();
                                }
                                if root.is_some() && ui.button("New folder").clicked() {
                                    want_new = Some(true);
                                    ui.close();
                                }
                                if ui.button("Open folder…").clicked() {
                                    pick = true;
                                    ui.close();
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                    if root.is_none() {
                        ui.add_space(8.0);
                        ui.vertical_centered(|ui| {
                            let (face, _) = ui.allocate_exact_size(Vec2::splat(72.0), egui::Sense::hover());
                            panda::paint(ui.painter(), face.center(), 36.0);
                            ui.add_space(6.0);
                            ui.label(RichText::new("No folder open").weak());
                            ui.add_space(8.0);
                            if ui.button("Open folder").clicked() {
                                pick = true;
                            }
                        });
                    } else if shown {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| tree(ui, entries, &mut open, &mut acts, active, 0));
                    }
                });
                if let Some(is_dir) = want_new {
                    self.new_item = Some((is_dir, String::new()));
                }
                if pick {
                    self.queue.push(Cmd::OpenFolder);
                }
                self.queue.extend(pressed);
                self.open_queue.extend(open);
                for a in acts {
                    self.tree_act(a);
                }
            } else {
                let mut pressed = vec![];
                egui::Panel::left("side_rail").exact_size(44.0).resizable(false).show(ui, |ui| {
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| side_buttons(ui, &mut pressed));
                });
                self.queue.extend(pressed);
            }
            if self.preview {
                egui::Panel::right("preview").default_size(340.0).show(ui, |ui| self.preview_panel(ui));
            }
        }
        if !self.distraction {
            self.split_panel(ui);
        }
        let bg = ctx.global_style().visuals.extreme_bg_color;
        // Distraction-free mode: a centered reading column instead of edge-to-edge text.
        let side = if self.distraction { ((ui.available_width() - 780.0) / 2.0).clamp(12.0, 600.0) as i8 } else { 8 };
        let margin = egui::Margin { left: side, right: side, top: if self.distraction { 28 } else { 6 }, bottom: 6 };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg).inner_margin(margin)).show(ui, |ui| {
            if self.s.bamboo {
                panda::bamboo(ui.painter(), ui.max_rect(), ui.visuals().hyperlink_color);
            }
            self.editor(ui, &ctx)
        });
        self.windows(&ctx);
        self.extra_windows(&ctx);
        self.new_item_window(&ctx);
        Self::resize_edges(&ctx);
        // thin outline so the frameless window doesn't melt into whatever is behind it
        let border = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, eid("border")));
        let radius = if ctx.input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true)) { 0.0 } else { f32::from(WINDOW_RADIUS) };
        border.rect_stroke(ctx.content_rect(), radius, egui::Stroke::new(1.0, Color32::from_gray(128).gamma_multiply(0.5)), egui::StrokeKind::Inside);
    }
}

fn icon() -> egui::IconData {
    egui::IconData { rgba: panda::rgba(64), width: 64, height: 64 }
}

/// Our window has no system frame, so ask Windows 11 to round it anyway (it squares itself when maximized).
/// shortcut: Windows picks the radius (about 8px); a bigger one needs a transparent window.
fn round_corners(window: &impl raw_window_handle::HasWindowHandle) {
    #[cfg(windows)]
    if let Ok(raw_window_handle::RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const u32, size: u32) -> i32;
        }
        const CORNER_PREFERENCE: u32 = 33;
        let round: u32 = 2;
        // SAFETY: a live window handle and a 4-byte value, as the attribute expects. Older Windows just returns an error.
        unsafe { DwmSetWindowAttribute(h.hwnd.get(), CORNER_PREFERENCE, &round, 4) };
    }
}

fn main() -> eframe::Result {
    // used by installer\build.ps1 to draw the icon and wizard pictures
    let mut raw = env::args_os().skip(1);
    if raw.next().is_some_and(|a| a == "--write-installer-art") {
        if let Some(dir) = raw.next() {
            if panda::write_installer_art(Path::new(&dir)).is_err() {
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let s = Settings::load();
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let mut vp = egui::ViewportBuilder::default().with_inner_size([900.0, 650.0]).with_min_inner_size([420.0, 300.0]).with_icon(icon()).with_decorations(false);
    if let Some([x, y, w, h]) = s.window {
        vp = vp.with_position([x, y]).with_inner_size([w, h]);
    }
    vp = vp.with_maximized(s.maximized);
    eframe::run_native(
        "Scribble",
        eframe::NativeOptions { viewport: vp, ..Default::default() },
        Box::new(move |cc| {
            round_corners(cc);
            Ok(Box::new(App::new(s, args)))
        }),
    )
}

#[cfg(test)]
mod tree_tests {
    #[test]
    fn scan_reads_one_level_folders_first() {
        let root = std::env::temp_dir().join(format!("scribble-scan-{}", std::process::id()));
        for d in ["b_dir/deeper", ".git", "target"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("a.txt"), "").unwrap();
        std::fs::write(root.join(".env"), "").unwrap();
        let got: Vec<String> = super::scan(&root).into_iter().map(|e| e.name).collect();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(got, ["b_dir", "target", ".env", "a.txt"]);
    }
}
