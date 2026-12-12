//! Quick Open, Find in Folder, tree rename / delete / bulk rename, the split pane and spell checking.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
};

use eframe::egui::{self, text::LayoutJob, Align2, Color32, Context, FontId, Key, Modifiers, RichText, Vec2};

use crate::{bold_family, edit, eid, find, hash_str, inline, scan, syntax, syntax::Lang, tools, win, App, Cmd};

pub enum TreeAct {
    Rename(PathBuf),
    Delete(PathBuf),
    BulkRename(PathBuf),
}

struct QuickOpen {
    query: String,
    root: PathBuf,
    files: Vec<PathBuf>,
    selected: usize,
}

#[derive(Default)]
struct Search {
    query: String,
    case: bool,
    running: Option<mpsc::Receiver<Vec<tools::Hit>>>,
    hits: Option<Vec<tools::Hit>>,
    focus: bool,
}

struct Bulk {
    dir: PathBuf,
    names: Vec<String>,
    find: String,
    replace: String,
}

pub struct SpellPopup {
    /// The misspelled word, as a char range.
    pub a: usize,
    pub b: usize,
    pub words: Vec<String>,
    /// Where the popup was drawn last frame, so it stays open while the pointer is on it.
    pub area: egui::Rect,
}

#[derive(Default)]
pub struct Extras {
    quick: Option<QuickOpen>,
    search: Option<Search>,
    rename: Option<(PathBuf, String)>,
    delete: Option<PathBuf>,
    bulk: Option<Bulk>,
    /// A match to select once its file has opened: (file, start, end).
    jump: Option<(PathBuf, usize, usize)>,
    /// uid of the tab shown in the right-hand pane.
    pub split: Option<u64>,
    pub split_focused: bool,
    /// Files of closed tabs, newest last.
    pub closed: Vec<PathBuf>,
    /// The command whose shortcut is being recorded in Settings.
    pub recording: Option<Cmd>,
    pub speller: Option<Option<win::Speller>>,
    misses: Option<(u64, Arc<Vec<(usize, usize)>>)>,
    /// The popup under the hovered misspelling.
    pub spell_pop: Option<SpellPopup>,
}

/// The same highlighting for both editor panes.
#[allow(clippy::too_many_arguments)]
pub fn editor_job(text: &str, lang: Lang, font: FontId, line_height: f32, wrap: f32, dark: bool, plain: Color32, spacing: f32, reveal: (usize, usize)) -> LayoutJob {
    if matches!(lang, Lang::Plain | Lang::Markdown) {
        inline::layout_inline(text, &font, &bold_family(), spacing, wrap, plain, reveal)
    } else {
        syntax::layout_job(text, lang, font, line_height, wrap, dark, plain)
    }
}

fn dialog(title: &str) -> egui::Window<'_> {
    egui::Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_TOP, [0.0, 70.0])
}

fn shown_path(p: &Path, root: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

impl App {
    pub(crate) fn close_dialogs(&mut self) -> bool {
        let x = &mut self.x;
        let open = x.quick.is_some() || x.search.is_some() || x.rename.is_some() || x.delete.is_some() || x.bulk.is_some();
        (x.quick, x.search, x.rename, x.delete, x.bulk) = (None, None, None, None, None);
        open
    }

    pub(crate) fn quick_open(&mut self) {
        let (root, files) = match &self.sidebar {
            Some((root, _)) => (root.clone(), tools::walk(root)),
            None => (PathBuf::new(), self.s.recent.clone()),
        };
        self.x.quick = Some(QuickOpen { query: String::new(), root, files, selected: 0 });
    }

    pub(crate) fn find_in_folder(&mut self) {
        if self.sidebar.is_none() {
            self.status = "Open a folder first, then search it".into();
            self.queue.push(Cmd::OpenFolder);
            return;
        }
        let mut search = self.x.search.take().unwrap_or_default();
        search.focus = true;
        self.x.search = Some(search);
    }

    pub(crate) fn toggle_split(&mut self) {
        self.x.split = match self.x.split {
            Some(_) => None,
            // show the neighboring tab if there is one, else this same file
            None => Some(self.docs[(self.active + 1) % self.docs.len()].uid),
        };
    }

    pub(crate) fn tree_act(&mut self, act: TreeAct) {
        match act {
            TreeAct::Rename(p) => {
                let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                self.x.rename = Some((p, name));
            }
            TreeAct::Delete(p) => self.x.delete = Some(p),
            TreeAct::BulkRename(dir) => self.bulk_rename(dir),
        }
    }

    pub(crate) fn bulk_rename(&mut self, dir: PathBuf) {
        let mut names: Vec<String> = fs::read_dir(&dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != ".git").collect()).unwrap_or_default();
        names.sort_by_key(|n| n.to_lowercase());
        self.x.bulk = Some(Bulk { dir, names, find: String::new(), replace: String::new() });
    }

    fn rescan(&mut self) {
        if let Some((root, _)) = &self.sidebar {
            self.sidebar = Some((root.clone(), scan(root)));
        }
    }

    /// Open tabs follow their files when those are renamed.
    fn retarget(&mut self, old: &Path, new: &Path) {
        for d in &mut self.docs {
            let Some(rest) = d.path.as_ref().and_then(|p| p.strip_prefix(old).ok()) else { continue };
            d.path = Some(if rest.as_os_str().is_empty() { new.to_path_buf() } else { new.join(rest) });
        }
    }

    pub(crate) fn apply_jump(&mut self, ctx: &Context) {
        let Some((path, a, b)) = self.x.jump.take() else { return };
        if self.doc().path.as_ref() == Some(&path) {
            self.set_sel(ctx, a, b);
            self.focus_editor = true;
        }
    }

    pub(crate) fn extra_windows(&mut self, ctx: &Context) {
        self.quick_window(ctx);
        self.search_window(ctx);
        self.rename_window(ctx);
        self.delete_window(ctx);
        self.bulk_window(ctx);
    }

    fn quick_window(&mut self, ctx: &Context) {
        let Some(mut q) = self.x.quick.take() else { return };
        let (up, down, enter) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter)));
        let hits: Vec<PathBuf> = tools::rank(&q.query, &q.root, &q.files, 12).into_iter().cloned().collect();
        let last = hits.len().saturating_sub(1);
        q.selected = if down { q.selected + 1 } else if up { q.selected.saturating_sub(1) } else { q.selected }.min(last);
        let mut pick = enter.then(|| hits.get(q.selected).cloned()).flatten();
        dialog("Quick Open").show(ctx, |ui| {
            ui.set_width(440.0);
            let r = ui.add(egui::TextEdit::singleline(&mut q.query).hint_text("type part of a file name").desired_width(f32::INFINITY));
            r.request_focus();
            if r.changed() {
                q.selected = 0;
            }
            if hits.is_empty() {
                ui.weak(if q.files.is_empty() { "Open a folder to jump between its files." } else { "No file matches." });
            }
            for (i, p) in hits.iter().enumerate() {
                let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let folder = p.parent().map_or(String::new(), |d| shown_path(d, &q.root));
                if ui.selectable_label(i == q.selected, format!("{name}    {folder}")).clicked() {
                    pick = Some(p.clone());
                }
            }
        });
        match pick {
            Some(p) => {
                self.open_queue.push(p);
                ctx.request_repaint();
            }
            None => self.x.quick = Some(q),
        }
    }

    fn search_window(&mut self, ctx: &Context) {
        let Some(mut s) = self.x.search.take() else { return };
        let Some(root) = self.sidebar.as_ref().map(|(r, _)| r.clone()) else { return };
        if let Some(found) = s.running.as_ref().and_then(|rx| rx.try_recv().ok()) {
            s.hits = Some(found);
            s.running = None;
        }
        let (mut open, mut start, mut pick) = (true, false, None);
        dialog("Find in Folder").open(&mut open).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut s.query).hint_text("text to find, then Enter").desired_width(420.0));
                if s.focus {
                    r.request_focus();
                    s.focus = false;
                }
                start = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.toggle_value(&mut s.case, "Aa").on_hover_text("Match case");
                start |= ui.button("Search").clicked();
            });
            if s.running.is_some() {
                ui.spinner();
                return;
            }
            let Some(hits) = &s.hits else { return };
            let files: HashSet<&PathBuf> = hits.iter().map(|h| &h.path).collect();
            ui.weak(match hits.len() {
                0 => "No matches.".into(),
                n if n >= tools::MAX_HITS => format!("Showing the first {n} matches"),
                n => format!("{n} matches in {} files", files.len()),
            });
            egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                let mut current: Option<&PathBuf> = None;
                for h in hits {
                    if current != Some(&h.path) {
                        current = Some(&h.path);
                        ui.add_space(4.0);
                        ui.label(RichText::new(shown_path(&h.path, &root)).strong().color(ui.visuals().hyperlink_color));
                    }
                    if ui.add(egui::Button::new(format!("{:>5}  {}", h.line, h.preview)).frame_when_inactive(false).truncate()).clicked() {
                        pick = Some((h.path.clone(), h.at.0, h.at.1));
                    }
                }
            });
        });
        if start && !s.query.is_empty() {
            if let Ok(re) = find::build(&s.query, s.case, false, false) {
                // off the UI thread: a big folder takes a moment
                let (tx, rx) = mpsc::channel();
                let (dir, ctx2) = (root.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(tools::search(&dir, &re));
                    ctx2.request_repaint();
                });
                s.running = Some(rx);
                s.hits = None;
            }
        }
        if let Some(p) = pick {
            self.open_queue.push(p.0.clone());
            self.x.jump = Some(p);
            ctx.request_repaint();
        }
        if open {
            self.x.search = Some(s);
        }
    }

    fn rename_window(&mut self, ctx: &Context) {
        let Some((path, mut name)) = self.x.rename.take() else { return };
        let (mut keep, mut ok) = (true, false);
        dialog("Rename").show(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0));
            r.request_focus();
            ok = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.horizontal(|ui| {
                ok |= ui.button("Rename").clicked();
                keep = !ui.button("Cancel").clicked();
            });
        });
        if !ok {
            self.x.rename = keep.then_some((path, name));
            return;
        }
        let old = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let new = path.with_file_name(&name);
        if name == old {
            return;
        }
        let case_only = name.to_lowercase() == old.to_lowercase();
        // reuse the bulk planner's name rules on this single name
        if tools::plan_rename(std::slice::from_ref(&old), &old, &name).is_err() {
            self.status = format!("\"{name}\" isn't a valid name");
        } else if !case_only && new.exists() {
            self.status = format!("\"{name}\" already exists");
        } else if let Err(e) = fs::rename(&path, &new) {
            self.status = format!("Couldn't rename: {e}");
        } else {
            self.retarget(&path, &new);
            self.rescan();
        }
    }

    fn delete_window(&mut self, ctx: &Context) {
        let Some(path) = self.x.delete.take() else { return };
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let inside = fs::read_dir(&path).map(|rd| rd.count()).ok();
        let (mut keep, mut yes) = (true, false);
        dialog("Delete").show(ctx, |ui| {
            ui.label(format!("Move \"{name}\" to the Recycle Bin?"));
            if let Some(n) = inside.filter(|n| *n > 0) {
                ui.weak(format!("It is a folder with {n} items in it, and everything inside goes too."));
            }
            ui.horizontal(|ui| {
                yes = ui.button("Move to Recycle Bin").clicked();
                keep = !ui.button("Cancel").clicked();
            });
        });
        if !yes {
            self.x.delete = keep.then_some(path);
            return;
        }
        if win::recycle(&path) {
            // keep the text of any open tab: it is now unsaved work
            for d in self.docs.iter_mut().filter(|d| d.path.as_ref().is_some_and(|p| p.starts_with(&path))) {
                d.dirty = true;
            }
            self.rescan();
        } else {
            self.status = format!("\"{name}\" was not deleted");
        }
    }

    fn bulk_window(&mut self, ctx: &Context) {
        let Some(mut b) = self.x.bulk.take() else { return };
        let (mut open, mut go) = (true, false);
        let plan = tools::plan_rename(&b.names, &b.find, &b.replace);
        dialog("Bulk Rename").open(&mut open).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.weak(format!("In {}", b.dir.display()));
            egui::Grid::new("bulk").num_columns(2).show(ui, |ui| {
                ui.label("Find in names");
                ui.add(egui::TextEdit::singleline(&mut b.find).desired_width(300.0));
                ui.end_row();
                ui.label("Replace with");
                ui.add(egui::TextEdit::singleline(&mut b.replace).desired_width(300.0));
                ui.end_row();
            });
            match &plan {
                Err(why) => {
                    ui.colored_label(Color32::LIGHT_RED, why);
                }
                Ok(plan) => {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (old, new) in plan {
                            ui.label(format!("{old}  →  {new}"));
                        }
                    });
                    go = ui.add_enabled(!plan.is_empty(), egui::Button::new(format!("Rename {} items", plan.len()))).clicked();
                }
            }
        });
        if go {
            let mut failed = 0;
            for (old, new) in plan.unwrap_or_default() {
                let (from, to) = (b.dir.join(old), b.dir.join(new));
                match fs::rename(&from, &to) {
                    Ok(()) => self.retarget(&from, &to),
                    Err(_) => failed += 1,
                }
            }
            self.status = if failed == 0 { "Renamed".into() } else { format!("{failed} items couldn't be renamed") };
            self.rescan();
        } else if open {
            self.x.bulk = Some(b);
        }
    }

    /// The right-hand editor. It is a plain editor: no line numbers, suggestions or formatting bar.
    pub(crate) fn split_panel(&mut self, ui: &mut egui::Ui) {
        self.x.split_focused = false;
        let Some(uid) = self.x.split else { return };
        let Some(i) = self.docs.iter().position(|d| d.uid == uid) else {
            self.x.split = None; // its tab was closed
            return;
        };
        let font = self.editor_font();
        let spacing = self.s.line_spacing;
        let (lh, wrap, text_color) = (font.size * spacing, self.s.wrap, self.s.text_color);
        let half = ui.ctx().content_rect().width() * 0.36;
        let bg = ui.visuals().extreme_bg_color;
        let mut chosen = uid;
        let mut close = false;
        egui::Panel::right("split").default_size(half).resizable(true).frame(egui::Frame::new().fill(bg).inner_margin(8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("split_tab").selected_text(self.docs[i].name()).show_ui(ui, |ui| {
                    for d in &self.docs {
                        ui.selectable_value(&mut chosen, d.uid, d.name());
                    }
                });
                close = ui.button("Close split").clicked();
            });
            ui.separator();
            let dark = ui.visuals().dark_mode;
            let plain = text_color.map_or(ui.visuals().text_color(), |[r, g, b]| Color32::from_rgb(r, g, b));
            let d = &mut self.docs[i];
            let lang = d.lang();
            let area = if wrap { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
            area.auto_shrink(false).id_salt(("split_scroll", uid)).show(ui, |ui| {
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_w: f32| {
                    let ww = if wrap { wrap_w } else { f32::INFINITY };
                    ui.painter().layout_job(editor_job(buf.as_str(), lang, font.clone(), lh, ww, dark, plain, spacing, (usize::MAX, usize::MAX)))
                };
                let size = Vec2::new(ui.available_width(), ui.available_height());
                let r = ui.add(egui::TextEdit::multiline(&mut d.text).id(eid(("split", uid))).frame(egui::Frame::NONE).desired_width(size.x).min_size(size).lock_focus(true).layouter(&mut layouter));
                if r.changed() {
                    d.dirty = true;
                }
                self.x.split_focused = r.has_focus();
            });
        });
        self.x.split = (!close).then_some(chosen);
    }

    /// Misspelled char ranges in the active tab. Only prose (plain text and Markdown) is checked.
    pub(crate) fn spelling(&mut self) -> Arc<Vec<(usize, usize)>> {
        let d = &self.docs[self.active];
        // shortcut: the whole text is re-checked after each change, so very long files are skipped
        if !self.s.spell || !matches!(d.lang(), Lang::Plain | Lang::Markdown) || d.text.len() > 100_000 {
            return Arc::default();
        }
        let key = hash_str(&d.text);
        if let Some((k, m)) = &self.x.misses {
            if *k == key {
                return m.clone();
            }
        }
        let Some(speller) = self.x.speller.get_or_insert_with(win::Speller::new) else { return Arc::default() };
        let mut misses = speller.check(&d.text);
        // not words: inline code, and the hidden formatting marks
        let skip: Vec<(usize, usize)> = inline::runs(&d.text).into_iter().filter(|r| r.2.code || r.2.dim).map(|r| (r.0, r.1)).collect();
        let bytes: Vec<usize> = d.text.char_indices().map(|c| c.0).collect();
        misses.retain(|&(a, _)| bytes.get(a).is_some_and(|&at| !skip.iter().any(|&(x, y)| at >= x && at < y)));
        let misses = Arc::new(misses);
        self.x.misses = Some((key, misses.clone()));
        misses
    }

    /// Replace a misspelled span, or (with None) add the word to the Windows dictionary.
    pub(crate) fn fix_spelling(&mut self, ctx: &Context, a: usize, b: usize, with: Option<String>) {
        let chars: Vec<char> = self.doc().text.chars().collect();
        if b > chars.len() {
            return;
        }
        match with {
            Some(w) => {
                let (head, tail): (String, String) = (chars[..a].iter().collect(), chars[b..].iter().collect());
                let end = a + w.chars().count();
                self.apply(ctx, edit::Edit { text: format!("{head}{w}{tail}"), sel: (end, end) });
            }
            None => {
                if let Some(Some(s)) = &self.x.speller {
                    s.add(&chars[a..b].iter().collect::<String>());
                }
                self.x.misses = None;
            }
        }
        self.x.spell_pop = None;
    }

    /// Keep the split pane's own tab safe: Save saves it, and editing commands don't silently hit the left pane.
    pub(crate) fn split_takes(&mut self, cmd: Cmd) -> bool {
        use Cmd::*;
        if !self.x.split_focused {
            return false;
        }
        match cmd {
            Save | SaveAs => {
                if let Some(i) = self.docs.iter().position(|d| Some(d.uid) == self.x.split) {
                    self.save_doc(i, matches!(cmd, SaveAs));
                }
                true
            }
            Dup | DelLine | MoveUp | MoveDown | Comment | Indent | Unindent | Trim | Sort | Dedupe | Upper | Lower | Title | Timestamp | Bold | Italic | Underline | Strike
            | InlineCode | BulletList | Quote | ClearStyles | CloseTab | Reload => {
                self.status = "That command works in the left pane; click there first".into();
                true
            }
            _ => false,
        }
    }
}

/// Highlights the hovered misspelling and offers Windows' spelling below it (above, near the bottom edge).
/// Returns the chosen fix: Some(word) replaces it, None adds it to the dictionary.
pub fn spell_popup(ui: &egui::Ui, word: egui::Rect, pop: &mut SpellPopup) -> Option<Option<String>> {
    ui.painter().rect_filled(word.expand(1.0), 4.0, Color32::from_rgba_unmultiplied(235, 90, 90, 55));
    let below = word.bottom() + 170.0 < ui.ctx().content_rect().bottom();
    let (pivot, at) = if below { (Align2::LEFT_TOP, word.left_bottom() + Vec2::new(0.0, 3.0)) } else { (Align2::LEFT_BOTTOM, word.left_top() - Vec2::new(0.0, 3.0)) };
    let mut fix = None;
    let shown = egui::Area::new(eid("spellpop")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(at).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            match pop.words.first() {
                Some(best) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(best).size(16.0).strong().color(ui.visuals().hyperlink_color));
                        if ui.button("Replace").clicked() {
                            fix = Some(Some(best.clone()));
                        }
                    });
                    if pop.words.len() > 1 {
                        ui.horizontal(|ui| {
                            for other in pop.words.iter().skip(1).take(3) {
                                if ui.small_button(other).on_hover_text("Replace with this").clicked() {
                                    fix = Some(Some(other.clone()));
                                }
                            }
                        });
                    }
                }
                None => {
                    ui.weak("No suggestions");
                }
            }
            if ui.add(egui::Button::new("Add to dictionary").small().frame(false)).clicked() {
                fix = Some(None);
            }
        });
    });
    pop.area = shown.response.rect;
    fix
}

/// Zigzag under a misspelled word.
pub fn squiggle(painter: &egui::Painter, from: f32, to: f32, y: f32) {
    let steps = ((to - from) / 3.0).max(2.0) as usize;
    let points = (0..=steps).map(|i| egui::pos2(from + (to - from) * i as f32 / steps as f32, y + if i % 2 == 0 { 0.0 } else { -2.5 })).collect();
    painter.add(egui::Shape::line(points, egui::Stroke::new(1.0, Color32::from_rgb(235, 90, 90))));
}

