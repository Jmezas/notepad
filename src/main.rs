// En Windows, sin consola de fondo al abrir la app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod files;
mod textops;

use encoding_rs::{Encoding, MACINTOSH, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};
use files::{Eol, Opened};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::text_editor::{self, Action, Binding, Content, Cursor, Edit, KeyPress, Position};
use iced::widget::{
    button, checkbox, column, container, mouse_area, opaque, operation, pick_list, row, rule, scrollable, space, stack, text,
    text_editor as editor_widget, text_input,
};
use iced::{Element, Event, Font, Length, Subscription, Task, Theme, event, system, window};
use regex::Regex;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use textops::{Case, Change, Hash, LineOp, Tool};

const MAX_UNDO: usize = 200;
const MENU_W: f32 = 104.0;
const BAR_H: f32 = 30.0;

pub fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .exit_on_close_request(false)
        .window_size((1000.0, 700.0))
        .default_font(Font::DEFAULT)
        .run()
}

// ---------- Lenguajes ----------

struct Lang {
    name: &'static str,
    token: &'static str,
    exts: &'static [&'static str],
}

const LANGS: &[Lang] = &[
    Lang { name: "Texto plano", token: "txt", exts: &["txt", "log"] },
    Lang { name: "Batch", token: "bat", exts: &["bat", "cmd"] },
    Lang { name: "C", token: "c", exts: &["c", "h"] },
    Lang { name: "C++", token: "cpp", exts: &["cpp", "cc", "cxx", "hpp", "hh"] },
    Lang { name: "C#", token: "cs", exts: &["cs"] },
    Lang { name: "CSS", token: "css", exts: &["css", "scss", "less"] },
    Lang { name: "Diff", token: "diff", exts: &["diff", "patch"] },
    Lang { name: "Dockerfile", token: "dockerfile", exts: &["dockerfile"] },
    Lang { name: "Go", token: "go", exts: &["go"] },
    Lang { name: "HTML", token: "html", exts: &["html", "htm", "vue"] },
    Lang { name: "INI", token: "ini", exts: &["ini", "conf", "cfg"] },
    Lang { name: "Java", token: "java", exts: &["java"] },
    Lang { name: "JavaScript", token: "js", exts: &["js", "mjs", "cjs", "jsx"] },
    Lang { name: "JSON", token: "json", exts: &["json", "jsonc"] },
    Lang { name: "Kotlin", token: "kt", exts: &["kt", "kts"] },
    Lang { name: "Lua", token: "lua", exts: &["lua"] },
    Lang { name: "Makefile", token: "makefile", exts: &["mk", "makefile"] },
    Lang { name: "Markdown", token: "md", exts: &["md", "markdown"] },
    Lang { name: "Objective-C", token: "m", exts: &["m", "mm"] },
    Lang { name: "Perl", token: "pl", exts: &["pl", "pm"] },
    Lang { name: "PHP", token: "php", exts: &["php"] },
    Lang { name: "PowerShell", token: "ps1", exts: &["ps1", "psm1"] },
    Lang { name: "Python", token: "py", exts: &["py", "pyw"] },
    Lang { name: "R", token: "r", exts: &["r"] },
    Lang { name: "Ruby", token: "rb", exts: &["rb"] },
    Lang { name: "Rust", token: "rs", exts: &["rs"] },
    Lang { name: "Scala", token: "scala", exts: &["scala"] },
    Lang { name: "Shell", token: "sh", exts: &["sh", "bash", "zsh"] },
    Lang { name: "SQL", token: "sql", exts: &["sql"] },
    Lang { name: "Swift", token: "swift", exts: &["swift"] },
    Lang { name: "TOML", token: "toml", exts: &["toml"] },
    Lang { name: "TypeScript", token: "ts", exts: &["ts", "tsx"] },
    Lang { name: "XML", token: "xml", exts: &["xml", "svg", "plist", "xaml"] },
    Lang { name: "YAML", token: "yaml", exts: &["yml", "yaml"] },
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct LangId(usize);

impl fmt::Display for LangId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(LANGS[self.0].name)
    }
}

fn detect_lang(path: Option<&Path>) -> usize {
    let Some(p) = path else { return 0 };
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| name.clone());
    LANGS.iter().position(|l| l.exts.contains(&ext.as_str())).unwrap_or(0)
}

// ---------- Codificaciones y fin de línea ----------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Enc(&'static Encoding);

const ENCODINGS: [Enc; 5] = [Enc(UTF_8), Enc(UTF_16LE), Enc(UTF_16BE), Enc(WINDOWS_1252), Enc(MACINTOSH)];

impl fmt::Display for Enc {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.0.name())
    }
}

impl fmt::Display for Eol {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Eol::Lf => "LF (Unix/macOS)",
            Eol::Crlf => "CRLF (Windows)",
            Eol::Cr => "CR (Mac clásico)",
        })
    }
}

const EOLS: [Eol; 3] = [Eol::Lf, Eol::Crlf, Eol::Cr];

// ---------- Documento ----------

struct Snap {
    text: String,
    cursor: Cursor,
}

struct Doc {
    id: u64,
    content: Content,
    path: Option<PathBuf>,
    encoding: &'static Encoding,
    eol: Eol,
    lang: usize,
    dirty: bool,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    typing: bool,
}

impl Doc {
    fn new(id: u64, path: Option<PathBuf>, o: Opened) -> Doc {
        Doc {
            id,
            lang: detect_lang(path.as_deref()),
            content: Content::with_text(&o.text),
            path,
            encoding: o.encoding,
            eol: o.eol,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: false,
        }
    }

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(|| "Sin título".to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// Texto completo con "\n" como separador.
    fn text(&self) -> String {
        let mut s = String::new();
        for (i, l) in self.content.lines().enumerate() {
            if i > 0 {
                s.push('\n');
            }
            s.push_str(&l.text);
        }
        s
    }

    /// Selección como offsets en bytes: (inicio, fin, ancla, cursor).
    fn sel(&self, t: &str) -> (usize, usize) {
        let c = self.content.cursor();
        let p = offset(t, c.position);
        let a = c.selection.map_or(p, |s| offset(t, s));
        (p.min(a), p.max(a))
    }

    fn select(&mut self, t: &str, anchor: usize, caret: usize) {
        let pos = position(t, caret);
        let selection = (anchor != caret).then(|| position(t, anchor));
        self.content.move_to(Cursor { position: pos, selection });
    }

    fn snapshot(&mut self) {
        let snap = Snap { text: self.text(), cursor: self.content.cursor() };
        self.undo.push(snap);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn restore(&mut self, s: Snap) {
        self.content = Content::with_text(&s.text);
        self.content.move_to(s.cursor);
        self.dirty = true;
        self.typing = false;
    }

    fn apply(&mut self, t: &str, c: Change) {
        self.snapshot();
        self.typing = false;
        self.select(t, c.start, c.end);
        if c.start != c.end || !c.text.is_empty() {
            self.content.perform(Action::Edit(Edit::Paste(Arc::new(c.text.clone()))));
        }
        let new = format!("{}{}{}", &t[..c.start], c.text, &t[c.end..]);
        self.select(&new, c.sel.0, c.sel.1);
        self.dirty = true;
    }
}

fn offset(t: &str, p: Position) -> usize {
    let mut off = 0;
    for (i, line) in t.split('\n').enumerate() {
        if i == p.line {
            return off + p.column.min(line.len());
        }
        off += line.len() + 1;
    }
    t.len()
}

fn position(t: &str, off: usize) -> Position {
    let off = off.min(t.len());
    let line = t[..off].matches('\n').count();
    let start = t[..off].rfind('\n').map_or(0, |i| i + 1);
    Position { line, column: off - start }
}

// ---------- Mensajes ----------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Cmd {
    New,
    Open,
    Save,
    SaveAs,
    SaveAll,
    Close,
    Reload,
    Quit,
    Undo,
    Redo,
    Find,
    Replace,
    FindNext,
    FindPrev,
    Count,
    ReplaceOne,
    ReplaceAll,
    FindInFiles,
    GoTo,
    Line(LineOp),
    Duplicate,
    DeleteLine,
    MoveUp,
    MoveDown,
    Join,
    Case(Case),
    Comment,
    Indent,
    Unindent,
    Tool(Tool),
    Hash(Hash),
    Wrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Record,
    Play,
    Complete,
    NextTab,
    PrevTab,
    Escape,
}

#[derive(Debug, Clone)]
enum Msg {
    Edit(Action),
    Cmd(Cmd),
    Menu(Option<usize>),
    Tab(usize),
    CloseTab(usize),
    Opened(Vec<(PathBuf, Result<Opened, String>)>),
    SaveTo(u64, Option<PathBuf>, bool),
    Confirm(Choice),
    FindText(String),
    ReplaceText(String),
    GotoText(String),
    MatchCase(bool),
    WholeWord(bool),
    UseRegex(bool),
    SetEncoding(Enc),
    SetEol(Eol),
    SetLang(LangId),
    Mode(iced::theme::Mode),
    CloseRequested,
    Dropped(PathBuf),
    SearchFolder(Option<PathBuf>),
    SearchDone(String),
    Tick,
}

impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Opened({} bytes)", self.text.len())
    }
}

impl Clone for Opened {
    fn clone(&self) -> Self {
        Opened { text: self.text.clone(), encoding: self.encoding, eol: self.eol }
    }
}

#[derive(Debug, Clone, Copy)]
enum Choice {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone)]
enum Step {
    Act(Action),
    Cmd(Cmd),
}

#[derive(PartialEq)]
enum Bar {
    None,
    Find,
    Replace,
    GoTo,
}

// ---------- Aplicación ----------

struct App {
    docs: Vec<Doc>,
    active: usize,
    next_id: u64,
    dark: bool,
    wrap: bool,
    font_size: f32,
    menu: Option<usize>,
    bar: Bar,
    find: String,
    replace: String,
    goto: String,
    match_case: bool,
    whole_word: bool,
    use_regex: bool,
    status: String,
    recording: Option<Vec<Step>>,
    macro_steps: Vec<Step>,
    confirm: Option<u64>,
    quitting: bool,
    session_dirty: bool,
}

impl App {
    fn boot() -> (App, Task<Msg>) {
        let mut app = App {
            docs: Vec::new(),
            active: 0,
            next_id: 1,
            dark: false,
            wrap: true,
            font_size: 14.0,
            menu: None,
            bar: Bar::None,
            find: String::new(),
            replace: String::new(),
            goto: String::new(),
            match_case: false,
            whole_word: false,
            use_regex: false,
            status: String::new(),
            recording: None,
            macro_steps: Vec::new(),
            confirm: None,
            quitting: false,
            session_dirty: false,
        };
        app.restore_session();
        let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.is_file()).collect();
        for p in args {
            app.open_path(p);
        }
        if app.docs.is_empty() {
            app.new_doc();
        }
        (app, system::theme().map(Msg::Mode))
    }

    fn title(&self) -> String {
        match self.docs.get(self.active) {
            Some(d) => format!("{}{} — Tinta", if d.dirty { "• " } else { "" }, d.name()),
            None => "Tinta".into(),
        }
    }

    fn theme(&self) -> Theme {
        if self.dark { Theme::Dark } else { Theme::Light }
    }

    fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            event::listen_with(global_event),
            window::close_requests().map(|_| Msg::CloseRequested),
            system::theme_changes().map(Msg::Mode),
            iced::time::every(Duration::from_secs(5)).map(|_| Msg::Tick),
        ])
    }

    fn doc(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    fn new_doc(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let o = Opened { text: String::new(), encoding: UTF_8, eol: default_eol() };
        self.docs.push(Doc::new(id, None, o));
        self.active = self.docs.len() - 1;
    }

    fn open_path(&mut self, p: PathBuf) {
        let p = std::fs::canonicalize(&p).unwrap_or(p);
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.active = i;
            return;
        }
        match files::read(&p) {
            Ok(o) => self.add_opened(p, o),
            Err(e) => self.status = format!("No se pudo abrir {}: {e}", p.display()),
        }
    }

    fn add_opened(&mut self, p: PathBuf, o: Opened) {
        // Reemplaza la pestaña inicial vacía y sin cambios.
        if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty && self.docs[0].text().is_empty() {
            self.docs.clear();
        }
        let id = self.next_id;
        self.next_id += 1;
        self.docs.push(Doc::new(id, Some(p), o));
        self.active = self.docs.len() - 1;
        self.session_dirty = true;
    }

    fn save_doc(&mut self, i: usize, ask: bool) -> Task<Msg> {
        let d = &self.docs[i];
        match (&d.path, ask) {
            (Some(p), false) => {
                let p = p.clone();
                self.write_doc(i, p);
                Task::none()
            }
            _ => {
                let id = d.id;
                let name = d.name();
                Task::perform(
                    async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|h| h.path().to_path_buf()) },
                    move |p| Msg::SaveTo(id, p, false),
                )
            }
        }
    }

    fn write_doc(&mut self, i: usize, p: PathBuf) -> bool {
        let d = &mut self.docs[i];
        match files::write(&p, &d.text(), d.encoding, d.eol) {
            Ok(()) => {
                d.lang = if d.path.as_ref() == Some(&p) { d.lang } else { detect_lang(Some(&p)) };
                d.path = Some(p);
                d.dirty = false;
                self.status = format!("Guardado {}", d.name());
                self.session_dirty = true;
                true
            }
            Err(e) => {
                self.status = format!("Error al guardar: {e}");
                false
            }
        }
    }

    fn close_doc(&mut self, i: usize) {
        self.docs.remove(i);
        if self.docs.is_empty() {
            self.new_doc();
        }
        self.active = self.active.min(self.docs.len() - 1);
        self.session_dirty = true;
    }

    fn regex(&self) -> Option<Regex> {
        if self.find.is_empty() {
            return None;
        }
        let mut pat = if self.use_regex { self.find.clone() } else { regex::escape(&self.find) };
        if self.whole_word {
            pat = format!(r"\b(?:{pat})\b");
        }
        if !self.match_case {
            pat = format!("(?i){pat}");
        }
        Regex::new(&pat).ok()
    }

    fn find_next(&mut self, back: bool) -> bool {
        let Some(re) = self.regex() else {
            self.status = "Expresión vacía o inválida".into();
            return false;
        };
        let t = self.doc().text();
        let (a, b) = self.doc().sel(&t);
        let hits: Vec<(usize, usize)> = re.find_iter(&t).map(|m| (m.start(), m.end())).filter(|m| m.0 != m.1).collect();
        let hit = if back {
            hits.iter().rev().find(|m| m.0 < a).or(hits.last())
        } else {
            hits.iter().find(|m| m.0 >= b && (m.0, m.1) != (a, b)).or(hits.first())
        };
        match hit {
            Some(&(s, e)) => {
                self.doc().select(&t, s, e);
                self.status.clear();
                true
            }
            None => {
                self.status = format!("No se encontró «{}»", self.find);
                false
            }
        }
    }

    fn replace_one(&mut self) {
        let Some(re) = self.regex() else { return };
        let t = self.doc().text();
        let (a, b) = self.doc().sel(&t);
        if let Some(c) = re.captures_at(&t, a).filter(|c| c.get(0).is_some_and(|m| m.start() == a && m.end() == b && a != b)) {
            let mut out = String::new();
            if self.use_regex {
                c.expand(&self.replace, &mut out);
            } else {
                out = self.replace.clone();
            }
            let len = out.len();
            self.doc().apply(&t, Change { start: a, end: b, text: out, sel: (a + len, a + len) });
        }
        self.find_next(false);
    }

    fn replace_all(&mut self) {
        let Some(re) = self.regex() else { return };
        let t = self.doc().text();
        let n = re.find_iter(&t).count();
        if n == 0 {
            self.status = format!("No se encontró «{}»", self.find);
            return;
        }
        let out = if self.use_regex { re.replace_all(&t, self.replace.as_str()) } else { re.replace_all(&t, regex::NoExpand(&self.replace)) };
        let out = out.into_owned();
        self.doc().apply(&t, Change { start: 0, end: t.len(), text: out, sel: (0, 0) });
        self.status = format!("{n} reemplazos");
    }

    fn text_op(&mut self, f: impl FnOnce(&str, usize, usize) -> Option<Change>) {
        let t = self.doc().text();
        let (a, b) = self.doc().sel(&t);
        match f(&t, a, b) {
            Some(c) => self.doc().apply(&t, c),
            None => self.status = "Nada que cambiar (¿hay selección?)".into(),
        }
    }

    fn edit(&mut self, action: Action) {
        let d = &mut self.docs[self.active];
        if let Action::Edit(e) = &action {
            let word_char = matches!(e, Edit::Insert(c) if !c.is_whitespace());
            if !(word_char && d.typing) {
                d.snapshot();
            }
            d.typing = word_char;
            d.dirty = true;
            self.session_dirty = true;
        } else if !matches!(action, Action::Scroll { .. }) {
            d.typing = false;
        }
        if let Some(rec) = &mut self.recording {
            if !matches!(action, Action::Scroll { .. } | Action::Click(_) | Action::Drag(_)) {
                rec.push(Step::Act(action.clone()));
            }
        }
        d.content.perform(action);
    }

    fn complete(&mut self) {
        let t = self.doc().text();
        let (a, b) = self.doc().sel(&t);
        if a != b {
            return;
        }
        let start = t[..a].rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + t[i..].chars().next().map_or(1, char::len_utf8));
        let partial = &t[start..a];
        let words = textops::completions(&t, partial);
        if words.is_empty() {
            self.status = "Sin sugerencias".into();
            return;
        }
        let mut common = words[0].clone();
        for w in &words[1..] {
            while !w.starts_with(&common) {
                common.pop();
            }
        }
        let rest = common[partial.len()..].to_string();
        if !rest.is_empty() {
            let end = a + rest.len();
            self.doc().apply(&t, Change { start: a, end: a, text: rest, sel: (end, end) });
        }
        self.status = if words.len() == 1 {
            String::new()
        } else {
            format!("Sugerencias: {}", words.iter().take(12).cloned().collect::<Vec<_>>().join(", "))
        };
    }

    fn command(&mut self, cmd: Cmd) -> Task<Msg> {
        self.menu = None;
        if let Some(rec) = &mut self.recording {
            if !matches!(cmd, Cmd::Record | Cmd::Play) {
                rec.push(Step::Cmd(cmd));
            }
        }
        match cmd {
            Cmd::New => self.new_doc(),
            Cmd::Open => {
                return Task::perform(
                    async {
                        let files = rfd::AsyncFileDialog::new().pick_files().await.unwrap_or_default();
                        files.into_iter().map(|h| h.path().to_path_buf()).map(|p| (p.clone(), files::read(&p))).collect()
                    },
                    Msg::Opened,
                );
            }
            Cmd::Save => return self.save_doc(self.active, false),
            Cmd::SaveAs => return self.save_doc(self.active, true),
            Cmd::SaveAll => {
                let mut tasks = Vec::new();
                for i in 0..self.docs.len() {
                    if self.docs[i].dirty {
                        tasks.push(self.save_doc(i, false));
                    }
                }
                return Task::batch(tasks);
            }
            Cmd::Close => return self.update(Msg::CloseTab(self.active)),
            Cmd::Reload => {
                if let Some(p) = self.doc().path.clone() {
                    match files::read(&p) {
                        Ok(o) => {
                            let id = self.doc().id;
                            let mut d = Doc::new(id, Some(p), o);
                            d.lang = self.doc().lang;
                            self.docs[self.active] = d;
                        }
                        Err(e) => self.status = format!("No se pudo recargar: {e}"),
                    }
                }
            }
            Cmd::Quit => return self.quit(),
            Cmd::Undo => {
                let d = self.doc();
                if let Some(s) = d.undo.pop() {
                    let cur = Snap { text: d.text(), cursor: d.content.cursor() };
                    d.redo.push(cur);
                    d.restore(s);
                }
            }
            Cmd::Redo => {
                let d = self.doc();
                if let Some(s) = d.redo.pop() {
                    let cur = Snap { text: d.text(), cursor: d.content.cursor() };
                    d.undo.push(cur);
                    d.restore(s);
                }
            }
            Cmd::Find | Cmd::Replace => {
                self.bar = if cmd == Cmd::Find { Bar::Find } else { Bar::Replace };
                if let Some(s) = self.doc().content.selection().filter(|s| !s.contains('\n') && !s.is_empty()) {
                    self.find = s;
                }
                return operation::focus("find");
            }
            Cmd::FindNext => {
                self.find_next(false);
            }
            Cmd::FindPrev => {
                self.find_next(true);
            }
            Cmd::Count => {
                if let Some(re) = self.regex() {
                    let n = re.find_iter(&self.doc().text()).count();
                    self.status = format!("{n} coincidencias");
                }
            }
            Cmd::ReplaceOne => self.replace_one(),
            Cmd::ReplaceAll => self.replace_all(),
            Cmd::FindInFiles => {
                if self.find.is_empty() {
                    self.bar = Bar::Find;
                    self.status = "Escribe el texto a buscar y vuelve a elegir «Buscar en archivos»".into();
                    return operation::focus("find");
                }
                return Task::perform(
                    async { rfd::AsyncFileDialog::new().pick_folder().await.map(|h| h.path().to_path_buf()) },
                    Msg::SearchFolder,
                );
            }
            Cmd::GoTo => {
                self.bar = Bar::GoTo;
                return operation::focus("goto");
            }
            Cmd::Line(op) => self.text_op(|t, a, b| textops::lines_op(t, a, b, op)),
            Cmd::Duplicate => self.text_op(textops::duplicate),
            Cmd::DeleteLine => self.text_op(textops::delete_lines),
            Cmd::MoveUp => self.text_op(|t, a, b| textops::move_lines(t, a, b, true)),
            Cmd::MoveDown => self.text_op(|t, a, b| textops::move_lines(t, a, b, false)),
            Cmd::Join => self.text_op(textops::join_lines),
            Cmd::Case(c) => self.text_op(|t, a, b| textops::convert_case(t, a, b, c)),
            Cmd::Comment => {
                let tok = LANGS[self.doc().lang].token;
                let ext = self.doc().path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase());
                let ext = ext.unwrap_or_else(|| tok.to_string());
                self.text_op(|t, a, b| textops::toggle_comment(t, a, b, &ext));
            }
            Cmd::Indent => self.text_op(|t, a, b| textops::indent(t, a, b, true)),
            Cmd::Unindent => self.text_op(|t, a, b| textops::indent(t, a, b, false)),
            Cmd::Tool(tool) => self.text_op(|t, a, b| textops::tool(t, a, b, tool)),
            Cmd::Hash(h) => {
                let d = self.doc();
                let data = d.content.selection().filter(|s| !s.is_empty()).unwrap_or_else(|| d.text());
                let (name, hex) = textops::hash(&data, h);
                self.status = format!("{name}: {hex} (copiado)");
                return iced::clipboard::write(hex);
            }
            Cmd::Wrap => self.wrap = !self.wrap,
            Cmd::ZoomIn => self.font_size = (self.font_size + 1.0).min(48.0),
            Cmd::ZoomOut => self.font_size = (self.font_size - 1.0).max(8.0),
            Cmd::ZoomReset => self.font_size = 14.0,
            Cmd::Record => match self.recording.take() {
                Some(steps) => {
                    self.status = format!("Macro grabada ({} pasos)", steps.len());
                    self.macro_steps = steps;
                }
                None => {
                    self.recording = Some(Vec::new());
                    self.status = "Grabando macro… (repite el comando para detener)".into();
                }
            },
            Cmd::Play => {
                let steps = self.macro_steps.clone();
                for s in steps {
                    match s {
                        Step::Act(a) => self.edit(a),
                        Step::Cmd(c) => {
                            let _ = self.command(c);
                        }
                    }
                }
            }
            Cmd::Complete => self.complete(),
            Cmd::NextTab => self.active = (self.active + 1) % self.docs.len(),
            Cmd::PrevTab => self.active = (self.active + self.docs.len() - 1) % self.docs.len(),
            Cmd::Escape => {
                if self.bar == Bar::GoTo {
                    if let Ok(n) = self.goto.parse::<usize>() {
                        let line = n.max(1).min(self.doc().content.line_count()) - 1;
                        let pos = Position { line, column: 0 };
                        self.doc().content.move_to(Cursor { position: pos, selection: None });
                    }
                    self.goto.clear();
                }
                if self.menu.is_none() {
                    self.bar = Bar::None;
                }
                return operation::focus("editor");
            }
        }
        Task::none()
    }

    fn quit(&mut self) -> Task<Msg> {
        self.save_session();
        iced::exit()
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Edit(a) => {
                self.menu = None;
                self.edit(a);
            }
            Msg::Cmd(c) => return self.command(c),
            Msg::Menu(m) => self.menu = if self.menu == m { None } else { m },
            Msg::Tab(i) => {
                self.active = i;
                self.menu = None;
            }
            Msg::CloseTab(i) => {
                self.active = i;
                if self.docs[i].dirty {
                    self.confirm = Some(self.docs[i].id);
                } else {
                    self.close_doc(i);
                }
            }
            Msg::Confirm(choice) => {
                let Some(id) = self.confirm.take() else { return Task::none() };
                let Some(i) = self.docs.iter().position(|d| d.id == id) else { return Task::none() };
                match choice {
                    Choice::Save => {
                        if let Some(p) = self.docs[i].path.clone() {
                            if self.write_doc(i, p) {
                                self.close_doc(i);
                            }
                        } else {
                            let name = self.docs[i].name();
                            return Task::perform(
                                async move { rfd::AsyncFileDialog::new().set_file_name(name).save_file().await.map(|h| h.path().to_path_buf()) },
                                move |p| Msg::SaveTo(id, p, true),
                            );
                        }
                    }
                    Choice::Discard => self.close_doc(i),
                    Choice::Cancel => {}
                }
            }
            Msg::SaveTo(id, p, close) => {
                if let (Some(p), Some(i)) = (p, self.docs.iter().position(|d| d.id == id)) {
                    if self.write_doc(i, p) && close {
                        self.close_doc(i);
                    }
                }
            }
            Msg::Opened(list) => {
                for (p, r) in list {
                    match r {
                        Ok(o) => self.add_opened(p, o),
                        Err(e) => self.status = format!("No se pudo abrir {}: {e}", p.display()),
                    }
                }
            }
            Msg::Dropped(p) => {
                if p.is_file() {
                    self.open_path(p);
                }
            }
            Msg::FindText(s) => self.find = s,
            Msg::ReplaceText(s) => self.replace = s,
            Msg::GotoText(s) => self.goto = s.chars().filter(char::is_ascii_digit).collect(),
            Msg::MatchCase(v) => self.match_case = v,
            Msg::WholeWord(v) => self.whole_word = v,
            Msg::UseRegex(v) => self.use_regex = v,
            Msg::SetEncoding(e) => {
                self.doc().encoding = e.0;
                self.doc().dirty = true;
            }
            Msg::SetEol(e) => {
                self.doc().eol = e;
                self.doc().dirty = true;
            }
            Msg::SetLang(l) => self.doc().lang = l.0,
            Msg::Mode(m) => self.dark = m == iced::theme::Mode::Dark,
            Msg::CloseRequested => return self.quit(),
            Msg::SearchFolder(Some(dir)) => {
                let Some(re) = self.regex() else { return Task::none() };
                let find = self.find.clone();
                return Task::perform(async move { search_files(&dir, &re, &find) }, Msg::SearchDone);
            }
            Msg::SearchFolder(None) => {}
            Msg::SearchDone(report) => {
                self.new_doc();
                let d = self.doc();
                d.content = Content::with_text(&report);
                d.dirty = true;
            }
            Msg::Tick => {
                if self.session_dirty && !self.quitting {
                    self.save_session();
                }
            }
        }
        Task::none()
    }

    // ---------- Sesión (como Notepad++: al salir no pregunta, guarda todo) ----------

    fn save_session(&mut self) {
        let dir = data_dir();
        let backup = dir.join("backup");
        let _ = std::fs::create_dir_all(&backup);
        if let Ok(old) = std::fs::read_dir(&backup) {
            for f in old.flatten() {
                let _ = std::fs::remove_file(f.path());
            }
        }
        let mut lines = Vec::new();
        for (i, d) in self.docs.iter().enumerate() {
            let text = d.text();
            if d.path.is_none() && !d.dirty && text.is_empty() {
                continue;
            }
            let mut bk = String::new();
            if d.dirty || d.path.is_none() {
                let f = backup.join(format!("{i}.txt"));
                if std::fs::write(&f, text.as_bytes()).is_ok() {
                    bk = f.to_string_lossy().into_owned();
                }
            }
            let path = d.path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            lines.push(format!("{path}\t{bk}\t{}\t{}\t{}", d.encoding.name(), d.eol.label(), d.lang));
        }
        let _ = std::fs::write(dir.join("session.txt"), lines.join("\n"));
        self.session_dirty = false;
    }

    fn restore_session(&mut self) {
        let Ok(s) = std::fs::read_to_string(data_dir().join("session.txt")) else { return };
        for line in s.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 5 {
                continue;
            }
            let path = (!f[0].is_empty()).then(|| PathBuf::from(f[0]));
            let encoding = Encoding::for_label(f[2].as_bytes()).unwrap_or(UTF_8);
            let eol = Eol::from_label(f[3]);
            let lang = f[4].parse().unwrap_or(0).min(LANGS.len() - 1);
            let id = self.next_id;
            self.next_id += 1;
            if !f[1].is_empty() {
                if let Ok(text) = std::fs::read_to_string(f[1]) {
                    let mut d = Doc::new(id, path, Opened { text, encoding, eol });
                    d.lang = lang;
                    d.dirty = true;
                    self.docs.push(d);
                }
            } else if let Some(p) = path {
                if let Ok(mut o) = files::read(&p) {
                    o.encoding = encoding;
                    let mut d = Doc::new(id, Some(p), o);
                    d.lang = lang;
                    self.docs.push(d);
                }
            }
        }
    }

    // ---------- Vista ----------

    fn view(&self) -> Element<'_, Msg> {
        let d = &self.docs[self.active];

        let menubar = row(MENUS.iter().enumerate().map(|(i, (name, _))| {
            button(text(*name).size(13))
                .width(MENU_W)
                .height(BAR_H)
                .style(if self.menu == Some(i) { button::secondary } else { button::text })
                .on_press(Msg::Menu(Some(i)))
                .into()
        }));

        let tabs = scrollable(row(self.docs.iter().enumerate().map(|(i, doc)| {
            let label = format!("{}{}", if doc.dirty { "● " } else { "" }, doc.name());
            row![
                button(text(label).size(13)).style(if i == self.active { button::primary } else { button::text }).on_press(Msg::Tab(i)),
                button(text("×").size(13)).style(button::text).on_press(Msg::CloseTab(i)),
            ]
            .into()
        })))
        .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(4).scroller_width(4)));

        let indent: String = d.content.line(d.content.cursor().position.line).map_or(String::new(), |l| {
            l.text.chars().take_while(|c| *c == ' ' || *c == '\t').collect()
        });
        let has_selection = d.content.cursor().selection.is_some_and(|s| s.line != d.content.cursor().position.line);
        let editor = editor_widget(&d.content)
            .id("editor")
            .on_action(Msg::Edit)
            .key_binding(move |kp| key_binding(kp, &indent, has_selection))
            .font(Font::MONOSPACE)
            .size(self.font_size)
            .height(Length::Fill)
            .padding(10)
            .wrapping(if self.wrap { iced::widget::text::Wrapping::WordOrGlyph } else { iced::widget::text::Wrapping::None })
            .highlight(
                LANGS[d.lang].token,
                if self.dark { iced::highlighter::Theme::Base16Mocha } else { iced::highlighter::Theme::InspiredGitHub },
            );

        let mut body = column![container(menubar).width(Length::Fill), rule::horizontal(1), tabs, editor].spacing(0);

        match self.bar {
            Bar::None => {}
            Bar::GoTo => {
                body = body.push(
                    row![
                        text("Ir a la línea:").size(13),
                        text_input("número", &self.goto).id("goto").on_input(Msg::GotoText).on_submit(Msg::Cmd(Cmd::Escape)).width(120),
                        button(text("Ir").size(13)).on_press(Msg::Cmd(Cmd::Escape)),
                        button(text("×").size(13)).style(button::text).on_press(Msg::Cmd(Cmd::Escape)),
                    ]
                    .spacing(8)
                    .padding(6)
                    .align_y(iced::Center),
                );
            }
            Bar::Find | Bar::Replace => {
                let mut find_row = row![
                    text_input("Buscar", &self.find).id("find").on_input(Msg::FindText).on_submit(Msg::Cmd(Cmd::FindNext)).width(260),
                    button(text("Anterior").size(13)).on_press(Msg::Cmd(Cmd::FindPrev)),
                    button(text("Siguiente").size(13)).on_press(Msg::Cmd(Cmd::FindNext)),
                    button(text("Contar").size(13)).style(button::secondary).on_press(Msg::Cmd(Cmd::Count)),
                    button(text("En archivos…").size(13)).style(button::secondary).on_press(Msg::Cmd(Cmd::FindInFiles)),
                    checkbox(self.match_case).label("Aa").on_toggle(Msg::MatchCase),
                    checkbox(self.whole_word).label("Palabra").on_toggle(Msg::WholeWord),
                    checkbox(self.use_regex).label("Regex").on_toggle(Msg::UseRegex),
                    space::horizontal(),
                    button(text("×").size(13)).style(button::text).on_press(Msg::Cmd(Cmd::Escape)),
                ]
                .spacing(8)
                .align_y(iced::Center);
                if self.bar == Bar::Find {
                    find_row = find_row.push(button(text("Reemplazar…").size(13)).style(button::text).on_press(Msg::Cmd(Cmd::Replace)));
                }
                let mut bar = column![find_row].spacing(6).padding(6);
                if self.bar == Bar::Replace {
                    bar = bar.push(
                        row![
                            text_input("Reemplazar con", &self.replace).on_input(Msg::ReplaceText).on_submit(Msg::Cmd(Cmd::ReplaceOne)).width(260),
                            button(text("Reemplazar").size(13)).on_press(Msg::Cmd(Cmd::ReplaceOne)),
                            button(text("Reemplazar todo").size(13)).on_press(Msg::Cmd(Cmd::ReplaceAll)),
                        ]
                        .spacing(8)
                        .align_y(iced::Center),
                    );
                }
                body = body.push(container(bar).style(container::bordered_box).width(Length::Fill));
            }
        }

        let c = d.content.cursor();
        let col = d.content.line(c.position.line).map_or(0, |l| l.text.get(..c.position.column).map_or(0, |s| s.chars().count()));
        let status = row![
            text(format!("Ln {}, Col {}   ·   {} líneas", c.position.line + 1, col + 1, d.content.line_count())).size(12),
            text(&self.status).size(12),
            space::horizontal(),
            pick_list((0..LANGS.len()).map(LangId).collect::<Vec<_>>(), Some(LangId(d.lang)), Msg::SetLang).text_size(12),
            pick_list(ENCODINGS, Some(Enc(d.encoding)), Msg::SetEncoding).text_size(12),
            pick_list(EOLS, Some(d.eol), Msg::SetEol).text_size(12),
        ]
        .spacing(14)
        .padding([2, 8])
        .align_y(iced::Center);
        body = body.push(rule::horizontal(1)).push(status);

        let mut layers = stack![container(body).width(Length::Fill).height(Length::Fill)];

        if let Some(m) = self.menu {
            let items = column(MENUS[m].1.iter().map(|it| match it {
                Item::Sep => container(rule::horizontal(1)).padding([3, 0]).into(),
                Item::Cmd(label, keys, cmd) => button(
                    row![text(*label).size(13), space::horizontal(), text(shortcut_label(keys)).size(12)].spacing(24),
                )
                .width(Length::Fill)
                .style(button::text)
                .on_press(Msg::Cmd(*cmd))
                .into(),
            }))
            .width(290);
            let dropdown = container(items).style(container::bordered_box).padding(4);
            layers = layers.push(opaque(
                mouse_area(
                    column![
                        space().height(BAR_H),
                        row![space().width(MENU_W * m as f32), opaque(dropdown)],
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                )
                .on_press(Msg::Menu(None)),
            ));
        }

        if let Some(id) = self.confirm {
            let name = self.docs.iter().find(|d| d.id == id).map(Doc::name).unwrap_or_default();
            let dialog = container(
                column![
                    text(format!("¿Guardar los cambios de «{name}»?")).size(15),
                    text("Si no los guardas, se perderán.").size(13),
                    row![
                        button(text("Guardar")).on_press(Msg::Confirm(Choice::Save)),
                        button(text("No guardar")).style(button::danger).on_press(Msg::Confirm(Choice::Discard)),
                        button(text("Cancelar")).style(button::secondary).on_press(Msg::Confirm(Choice::Cancel)),
                    ]
                    .spacing(8),
                ]
                .spacing(12),
            )
            .style(container::bordered_box)
            .padding(20);
            layers = layers.push(opaque(container(dialog).center(Length::Fill)));
        }

        layers.into()
    }
}

// ---------- Teclado ----------

fn default_eol() -> Eol {
    if cfg!(windows) { Eol::Crlf } else { Eol::Lf }
}

/// Atajos globales. `command` es ⌘ en macOS y Ctrl en Windows/Linux.
fn shortcut(key: &Key, physical: keyboard::key::Physical, m: Modifiers) -> Option<Cmd> {
    use Cmd::*;
    if let Key::Named(n) = key.as_ref() {
        return match n {
            Named::F3 if m.shift() => Some(FindPrev),
            Named::F3 => Some(FindNext),
            Named::Escape => Some(Escape),
            Named::ArrowUp if m.alt() && !m.command() => Some(MoveUp),
            Named::ArrowDown if m.alt() && !m.command() => Some(MoveDown),
            Named::Tab if m.control() && m.shift() => Some(PrevTab),
            Named::Tab if m.control() => Some(NextTab),
            Named::Space if m.control() => Some(Complete),
            _ => None,
        };
    }
    if !m.command() {
        return None;
    }
    let c = key.to_latin(physical)?.to_ascii_lowercase();
    let (s, a) = (m.shift(), m.alt());
    Some(match c {
        'n' => New,
        'o' => Open,
        's' if s => SaveAs,
        's' if a => SaveAll,
        's' => Save,
        'w' => Close,
        'q' => Quit,
        'r' if s => Record,
        'r' => Reload,
        'z' if s => Redo,
        'z' => Undo,
        'y' => Redo,
        'f' if s => FindInFiles,
        'f' if a => Replace,
        'f' => Find,
        'g' if s => FindPrev,
        'g' => FindNext,
        'l' => GoTo,
        'd' => Duplicate,
        'k' if s => DeleteLine,
        'j' => Join,
        '/' => Comment,
        'u' if s => Case(textops::Case::Lower),
        'u' => Case(textops::Case::Upper),
        ']' => Indent,
        '[' => Unindent,
        '=' | '+' => ZoomIn,
        '-' => ZoomOut,
        '0' => ZoomReset,
        'p' if s => Play,
        _ => return None,
    })
}

fn global_event(e: Event, status: event::Status, _w: window::Id) -> Option<Msg> {
    match e {
        Event::Window(window::Event::FileDropped(p)) => Some(Msg::Dropped(p)),
        Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, modifiers, .. }) => {
            let cmd = shortcut(&key, physical_key, modifiers)?;
            // El editor ya resolvió el atajo; Escape siempre llega.
            (status == event::Status::Ignored || cmd == Cmd::Escape).then_some(Msg::Cmd(cmd))
        }
        _ => None,
    }
}

fn key_binding(kp: KeyPress, indent: &str, multi_line: bool) -> Option<Binding<Msg>> {
    if !matches!(kp.status, text_editor::Status::Focused { .. }) {
        return None;
    }
    if let Some(cmd) = shortcut(&kp.key, kp.physical_key, kp.modifiers) {
        if cmd != Cmd::Escape {
            return Some(Binding::Custom(Msg::Cmd(cmd)));
        }
    }
    match kp.key.as_ref() {
        Key::Named(Named::Enter) if !kp.modifiers.command() => {
            let mut seq = vec![Binding::Enter];
            seq.extend(indent.chars().map(Binding::Insert));
            Some(Binding::Sequence(seq))
        }
        Key::Named(Named::Tab) if kp.modifiers.shift() => Some(Binding::Custom(Msg::Cmd(Cmd::Unindent))),
        Key::Named(Named::Tab) if multi_line => Some(Binding::Custom(Msg::Cmd(Cmd::Indent))),
        Key::Named(Named::Tab) => Some(Binding::Insert('\t')),
        _ => Binding::from_key_press(kp),
    }
}

fn shortcut_label(keys: &str) -> String {
    if keys.is_empty() {
        return String::new();
    }
    let mac = cfg!(target_os = "macos");
    let mut out = String::new();
    for part in keys.split('+') {
        let p = match part {
            "Cmd" => if mac { "⌘" } else { "Ctrl+" },
            "Shift" => if mac { "⇧" } else { "Shift+" },
            "Alt" => if mac { "⌥" } else { "Alt+" },
            "Ctrl" => if mac { "⌃" } else { "Ctrl+" },
            k => k,
        };
        out.push_str(p);
    }
    out
}

// ---------- Menús ----------

enum Item {
    Cmd(&'static str, &'static str, Cmd),
    Sep,
}

use Item::Sep;

const MENUS: &[(&str, &[Item])] = &[
    (
        "Archivo",
        &[
            Item::Cmd("Nuevo", "Cmd+N", Cmd::New),
            Item::Cmd("Abrir…", "Cmd+O", Cmd::Open),
            Item::Cmd("Recargar del disco", "Cmd+R", Cmd::Reload),
            Sep,
            Item::Cmd("Guardar", "Cmd+S", Cmd::Save),
            Item::Cmd("Guardar como…", "Cmd+Shift+S", Cmd::SaveAs),
            Item::Cmd("Guardar todo", "Cmd+Alt+S", Cmd::SaveAll),
            Sep,
            Item::Cmd("Cerrar pestaña", "Cmd+W", Cmd::Close),
            Item::Cmd("Salir", "Cmd+Q", Cmd::Quit),
        ],
    ),
    (
        "Edición",
        &[
            Item::Cmd("Deshacer", "Cmd+Z", Cmd::Undo),
            Item::Cmd("Rehacer", "Cmd+Shift+Z", Cmd::Redo),
            Sep,
            Item::Cmd("Duplicar línea", "Cmd+D", Cmd::Duplicate),
            Item::Cmd("Eliminar línea", "Cmd+Shift+K", Cmd::DeleteLine),
            Item::Cmd("Subir línea", "Alt+↑", Cmd::MoveUp),
            Item::Cmd("Bajar línea", "Alt+↓", Cmd::MoveDown),
            Item::Cmd("Unir líneas", "Cmd+J", Cmd::Join),
            Sep,
            Item::Cmd("Comentar / descomentar", "Cmd+/", Cmd::Comment),
            Item::Cmd("Aumentar sangría", "Cmd+]", Cmd::Indent),
            Item::Cmd("Reducir sangría", "Cmd+[", Cmd::Unindent),
            Item::Cmd("Autocompletar palabra", "Ctrl+Space", Cmd::Complete),
            Sep,
            Item::Cmd("MAYÚSCULAS", "Cmd+U", Cmd::Case(Case::Upper)),
            Item::Cmd("minúsculas", "Cmd+Shift+U", Cmd::Case(Case::Lower)),
            Item::Cmd("Tipo Título", "", Cmd::Case(Case::Title)),
            Item::Cmd("Tipo oración", "", Cmd::Case(Case::Sentence)),
            Item::Cmd("iNVERTIR", "", Cmd::Case(Case::Invert)),
        ],
    ),
    (
        "Líneas",
        &[
            Item::Cmd("Ordenar A→Z", "", Cmd::Line(LineOp::SortAsc)),
            Item::Cmd("Ordenar Z→A", "", Cmd::Line(LineOp::SortDesc)),
            Item::Cmd("Ordenar sin distinguir mayúsculas", "", Cmd::Line(LineOp::SortCaseInsensitive)),
            Item::Cmd("Ordenar como números", "", Cmd::Line(LineOp::SortNumeric)),
            Item::Cmd("Invertir orden", "", Cmd::Line(LineOp::Reverse)),
            Sep,
            Item::Cmd("Quitar duplicadas", "", Cmd::Line(LineOp::Unique)),
            Item::Cmd("Quitar vacías", "", Cmd::Line(LineOp::RemoveEmpty)),
            Item::Cmd("Quitar espacios finales", "", Cmd::Line(LineOp::TrimTrailing)),
            Item::Cmd("Quitar espacios iniciales", "", Cmd::Line(LineOp::TrimLeading)),
            Sep,
            Item::Cmd("Tabulaciones → espacios", "", Cmd::Line(LineOp::TabsToSpaces)),
            Item::Cmd("Espacios → tabulaciones", "", Cmd::Line(LineOp::SpacesToTabs)),
        ],
    ),
    (
        "Buscar",
        &[
            Item::Cmd("Buscar…", "Cmd+F", Cmd::Find),
            Item::Cmd("Reemplazar…", "Cmd+Alt+F", Cmd::Replace),
            Item::Cmd("Siguiente", "Cmd+G", Cmd::FindNext),
            Item::Cmd("Anterior", "Cmd+Shift+G", Cmd::FindPrev),
            Item::Cmd("Contar coincidencias", "", Cmd::Count),
            Item::Cmd("Reemplazar todo", "", Cmd::ReplaceAll),
            Sep,
            Item::Cmd("Buscar en archivos…", "Cmd+Shift+F", Cmd::FindInFiles),
            Item::Cmd("Ir a la línea…", "Cmd+L", Cmd::GoTo),
        ],
    ),
    (
        "Ver",
        &[
            Item::Cmd("Ajuste de línea", "", Cmd::Wrap),
            Item::Cmd("Acercar", "Cmd+=", Cmd::ZoomIn),
            Item::Cmd("Alejar", "Cmd+-", Cmd::ZoomOut),
            Item::Cmd("Tamaño real", "Cmd+0", Cmd::ZoomReset),
            Sep,
            Item::Cmd("Pestaña siguiente", "Ctrl+Tab", Cmd::NextTab),
            Item::Cmd("Pestaña anterior", "Ctrl+Shift+Tab", Cmd::PrevTab),
        ],
    ),
    (
        "Herramientas",
        &[
            Item::Cmd("Base64: codificar", "", Cmd::Tool(Tool::Base64Encode)),
            Item::Cmd("Base64: decodificar", "", Cmd::Tool(Tool::Base64Decode)),
            Item::Cmd("URL: codificar", "", Cmd::Tool(Tool::UrlEncode)),
            Item::Cmd("URL: decodificar", "", Cmd::Tool(Tool::UrlDecode)),
            Sep,
            Item::Cmd("MD5 (copiar)", "", Cmd::Hash(Hash::Md5)),
            Item::Cmd("SHA-1 (copiar)", "", Cmd::Hash(Hash::Sha1)),
            Item::Cmd("SHA-256 (copiar)", "", Cmd::Hash(Hash::Sha256)),
            Item::Cmd("SHA-512 (copiar)", "", Cmd::Hash(Hash::Sha512)),
        ],
    ),
    (
        "Macro",
        &[
            Item::Cmd("Grabar / detener", "Cmd+Shift+R", Cmd::Record),
            Item::Cmd("Reproducir", "Cmd+Shift+P", Cmd::Play),
        ],
    ),
];

// ---------- Buscar en archivos ----------

fn search_files(dir: &Path, re: &Regex, find: &str) -> String {
    let mut out = format!("Buscar «{find}» en {}\n\n", dir.display());
    let mut hits = 0;
    let mut files_hit = 0;
    let walker = walkdir::WalkDir::new(dir).into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        e.depth() == 0 || !(n.starts_with('.') || n == "node_modules" || n == "target")
    });
    'outer: for e in walker.flatten() {
        if !e.file_type().is_file() || e.metadata().map_or(true, |m| m.len() > 5_000_000) {
            continue;
        }
        let Ok(bytes) = std::fs::read(e.path()) else { continue };
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let mut first = true;
        for (n, line) in text.lines().enumerate() {
            if re.is_match(line) {
                if first {
                    out.push_str(&format!("{}\n", e.path().display()));
                    files_hit += 1;
                    first = false;
                }
                out.push_str(&format!("  {:>6}: {}\n", n + 1, line.trim_end()));
                hits += 1;
                if hits >= 10_000 {
                    out.push_str("\n(Se alcanzó el límite de 10 000 resultados)\n");
                    break 'outer;
                }
            }
        }
    }
    out.push_str(&format!("\n{hits} coincidencias en {files_hit} archivos\n"));
    out
}

// ---------- Rutas ----------

fn data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Tinta")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(home).join("Tinta")
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("tinta")
    }
}
