use crate::doc::{self, Doc};
use crate::lang;
use base64::Engine;
use objc2::runtime::Sel;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSPasteboard, NSPasteboardTypeString, NSTextField, NSTextInputClient};
use objc2_foundation::{NSDate, NSDateFormatter, NSPoint, NSRange, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};

// ---------- Utilidades UTF-16 <-> bytes ----------

pub fn u16_at(s: &str, byte: usize) -> usize {
    s[..byte].encode_utf16().count()
}

pub fn byte_at(s: &str, u: usize) -> usize {
    let mut c = 0;
    for (i, ch) in s.char_indices() {
        if c >= u {
            return i;
        }
        c += ch.len_utf16();
    }
    s.len()
}

thread_local! {
    static SUPPRESS: Cell<bool> = const { Cell::new(false) };
    static RECORDING: Cell<bool> = const { Cell::new(false) };
    static MACRO: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
}

/// Ejecuta `f` sin que la grabación de macros registre los cambios.
pub fn suppress<R>(f: impl FnOnce() -> R) -> R {
    let old = SUPPRESS.with(|s| s.replace(true));
    let r = f();
    SUPPRESS.with(|s| s.set(old));
    r
}

/// Contexto de edición del documento activo, con offsets en bytes.
pub struct Ctx {
    pub d: std::rc::Rc<Doc>,
    pub text: String,
    pub a: usize,
    pub b: usize,
}

pub fn ctx(mtm: MainThreadMarker) -> Option<Ctx> {
    let d = doc::key(mtm)?;
    let text = d.text();
    let sel = d.view.selectedRange();
    let a = byte_at(&text, sel.location);
    let b = byte_at(&text, sel.location + sel.length);
    Some(Ctx { d, text, a, b })
}

impl Ctx {
    /// Reemplaza text[a..b] por `new` (con deshacer) y selecciona [sa, sb) en bytes del texto nuevo.
    pub fn replace(&self, a: usize, b: usize, new: &str, sa: usize, sb: usize) {
        let ua = u16_at(&self.text, a);
        let ub = u16_at(&self.text, b);
        let result = format!("{}{}{}", &self.text[..a], new, &self.text[b..]);
        suppress(|| unsafe {
            self.d.view.insertText_replacementRange(&NSString::from_str(new), NSRange::new(ua, ub - ua));
        });
        let sa = sa.min(result.len());
        let sb = sb.clamp(sa, result.len());
        let s = u16_at(&result, sa);
        let r = NSRange::new(s, u16_at(&result, sb) - s);
        self.d.view.setSelectedRange(r);
        self.d.view.scrollRangeToVisible(r);
    }

    /// Bloque de líneas de la selección, sin el salto final: (inicio, fin) en bytes.
    pub fn lines(&self, whole_if_empty: bool) -> (usize, usize) {
        let t = &self.text;
        if whole_if_empty && self.a == self.b {
            return (0, t.len());
        }
        let mut e = self.b;
        if e > self.a && t.as_bytes()[e - 1] == b'\n' {
            e -= 1;
        }
        let start = t[..self.a].rfind('\n').map_or(0, |i| i + 1);
        let end = t[e..].find('\n').map_or(t.len(), |i| e + i);
        (start, end)
    }

    pub fn map_lines(&self, whole_if_empty: bool, f: impl FnOnce(Vec<&str>) -> Vec<String>) {
        let (s, e) = self.lines(whole_if_empty);
        let out = f(self.text[s..e].split('\n').collect()).join("\n");
        if out != self.text[s..e] {
            self.replace(s, e, &out, s, s + out.len());
        }
    }

    pub fn map_selection(&self, f: impl FnOnce(&str) -> Option<String>) -> bool {
        if self.a == self.b {
            return false;
        }
        match f(&self.text[self.a..self.b]) {
            Some(out) => {
                self.replace(self.a, self.b, &out, self.a, self.a + out.len());
                true
            }
            None => false,
        }
    }
}

fn beep() {
    objc2_app_kit::NSBeep();
}

// ---------- Operaciones de línea ----------

pub fn duplicate(mtm: MainThreadMarker) {
    let Some(c) = ctx(mtm) else { return };
    if c.a != c.b {
        let s = c.text[c.a..c.b].to_string();
        c.replace(c.b, c.b, &s, c.b, c.b + s.len());
    } else {
        let (s, e) = c.lines(false);
        let line = format!("\n{}", &c.text[s..e]);
        let caret = c.a + line.len();
        c.replace(e, e, &line, caret, caret);
    }
}

pub fn delete_lines(mtm: MainThreadMarker) {
    let Some(c) = ctx(mtm) else { return };
    let (mut s, mut e) = c.lines(false);
    if e < c.text.len() {
        e += 1;
    } else if s > 0 {
        s -= 1;
    }
    c.replace(s, e, "", s, s);
}

pub fn move_lines(mtm: MainThreadMarker, up: bool) {
    let Some(c) = ctx(mtm) else { return };
    let (s, e) = c.lines(false);
    let t = &c.text;
    let cur = &t[s..e];
    if up {
        if s == 0 {
            return;
        }
        let ps = t[..s - 1].rfind('\n').map_or(0, |i| i + 1);
        let prev = &t[ps..s - 1];
        let shift = s - ps;
        c.replace(ps, e, &format!("{cur}\n{prev}"), c.a - shift, c.b - shift);
    } else {
        if e >= t.len() {
            return;
        }
        let ne = t[e + 1..].find('\n').map_or(t.len(), |i| e + 1 + i);
        let next = &t[e + 1..ne];
        let shift = next.len() + 1;
        c.replace(s, ne, &format!("{next}\n{cur}"), c.a + shift, c.b + shift);
    }
}

pub fn join_lines(mtm: MainThreadMarker) {
    let Some(c) = ctx(mtm) else { return };
    let (s, mut e) = c.lines(false);
    if !c.text[s..e].contains('\n') {
        if e >= c.text.len() {
            return;
        }
        e = c.text[e + 1..].find('\n').map_or(c.text.len(), |i| e + 1 + i);
    }
    let mut parts = c.text[s..e].split('\n');
    let mut out = parts.next().unwrap_or("").trim_end().to_string();
    for p in parts {
        let p = p.trim();
        if !p.is_empty() {
            out.push(' ');
            out.push_str(p);
        }
    }
    let end = s + out.len();
    c.replace(s, e, &out, end, end);
}

pub enum Sort {
    Asc,
    Desc,
    CaseInsensitive,
    Numeric,
    Reverse,
    Unique,
    RemoveEmpty,
    TrimTrailing,
    TrimLeading,
    TabsToSpaces,
    SpacesToTabs,
}

pub fn lines_op(mtm: MainThreadMarker, op: Sort) {
    let Some(c) = ctx(mtm) else { return };
    c.map_lines(true, |mut l| {
        match op {
            Sort::Asc => l.sort(),
            Sort::Desc => l.sort_by(|a, b| b.cmp(a)),
            Sort::CaseInsensitive => l.sort_by_key(|s| s.to_lowercase()),
            Sort::Numeric => l.sort_by(|a, b| {
                let n = |s: &str| s.trim().split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).next().and_then(|x| x.parse::<f64>().ok());
                n(a).partial_cmp(&n(b)).unwrap_or(std::cmp::Ordering::Equal)
            }),
            Sort::Reverse => l.reverse(),
            Sort::Unique => {
                let mut seen = std::collections::HashSet::new();
                l.retain(|s| seen.insert(*s));
            }
            Sort::RemoveEmpty => l.retain(|s| !s.trim().is_empty()),
            Sort::TrimTrailing => return l.iter().map(|s| s.trim_end().to_string()).collect(),
            Sort::TrimLeading => return l.iter().map(|s| s.trim_start().to_string()).collect(),
            Sort::TabsToSpaces => return l.iter().map(|s| s.replace('\t', "    ")).collect(),
            Sort::SpacesToTabs => {
                return l
                    .iter()
                    .map(|s| {
                        let n = s.len() - s.trim_start_matches(' ').len();
                        format!("{}{}{}", "\t".repeat(n / 4), " ".repeat(n % 4), &s[n..])
                    })
                    .collect()
            }
        }
        l.into_iter().map(String::from).collect()
    });
}

pub fn indent(mtm: MainThreadMarker, more: bool) {
    let Some(c) = ctx(mtm) else { return };
    c.map_lines(false, |l| {
        l.iter()
            .map(|s| {
                if more {
                    if s.is_empty() { String::new() } else { format!("\t{s}") }
                } else if let Some(r) = s.strip_prefix('\t') {
                    r.to_string()
                } else {
                    let n = (s.len() - s.trim_start_matches(' ').len()).min(4);
                    s[n..].to_string()
                }
            })
            .collect()
    });
}

pub fn toggle_comment(mtm: MainThreadMarker) {
    let Some(c) = ctx(mtm) else { return };
    let l = &lang::all()[c.d.lang.get()];
    if let Some(p) = l.line_comment {
        c.map_lines(false, |lines| {
            let non_empty: Vec<&&str> = lines.iter().filter(|s| !s.trim().is_empty()).collect();
            if non_empty.is_empty() {
                return lines.iter().map(|s| s.to_string()).collect();
            }
            let commented = non_empty.iter().all(|s| s.trim_start().starts_with(p));
            if commented {
                lines
                    .iter()
                    .map(|s| {
                        let n = s.len() - s.trim_start().len();
                        let rest = &s[n + p.len().min(s.len() - n)..];
                        let rest = if s.trim_start().starts_with(p) { rest.strip_prefix(' ').unwrap_or(rest) } else { &s[n..] };
                        format!("{}{}", &s[..n], rest)
                    })
                    .collect()
            } else {
                let ind = non_empty.iter().map(|s| s.len() - s.trim_start().len()).min().unwrap_or(0);
                lines
                    .iter()
                    .map(|s| if s.trim().is_empty() { s.to_string() } else { format!("{}{} {}", &s[..ind], p, &s[ind..]) })
                    .collect()
            }
        });
    } else if let Some((open, close)) = l.block_comment {
        let (s, e) = if c.a == c.b { c.lines(false) } else { (c.a, c.b) };
        let block = &c.text[s..e];
        let t = block.trim();
        let out = if t.starts_with(open) && t.ends_with(close) && t.len() >= open.len() + close.len() {
            let inner = &t[open.len()..t.len() - close.len()];
            let inner = inner.strip_prefix(' ').unwrap_or(inner);
            let inner = inner.strip_suffix(' ').unwrap_or(inner);
            block.replacen(t, inner, 1)
        } else {
            format!("{open} {block} {close}")
        };
        c.replace(s, e, &out, s, s + out.len());
    } else {
        beep();
    }
}

pub enum Case {
    Upper,
    Lower,
    Title,
    Invert,
    Sentence,
}

pub fn convert_case(mtm: MainThreadMarker, case: Case) {
    let Some(c) = ctx(mtm) else { return };
    let ok = c.map_selection(|s| {
        Some(match case {
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
            Case::Title => {
                let mut out = String::new();
                let mut start = true;
                for ch in s.chars() {
                    if start && ch.is_alphabetic() {
                        out.extend(ch.to_uppercase());
                        start = false;
                    } else {
                        out.extend(ch.to_lowercase());
                        start = !ch.is_alphanumeric();
                    }
                }
                out
            }
            Case::Invert => s
                .chars()
                .flat_map(|c| if c.is_uppercase() { c.to_lowercase().collect::<Vec<_>>() } else { c.to_uppercase().collect() })
                .collect(),
            Case::Sentence => {
                let mut out = String::new();
                let mut start = true;
                for ch in s.chars() {
                    if start && ch.is_alphabetic() {
                        out.extend(ch.to_uppercase());
                        start = false;
                    } else {
                        out.extend(ch.to_lowercase());
                        if matches!(ch, '.' | '!' | '?' | '\n') {
                            start = true;
                        }
                    }
                }
                out
            }
        })
    });
    if !ok {
        beep();
    }
}

// ---------- Herramientas ----------

pub enum Tool {
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
}

pub fn tool(mtm: MainThreadMarker, t: Tool) {
    let Some(c) = ctx(mtm) else { return };
    let b64 = base64::engine::general_purpose::STANDARD;
    let ok = c.map_selection(|s| match t {
        Tool::Base64Encode => Some(b64.encode(s.as_bytes())),
        Tool::Base64Decode => {
            let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            b64.decode(clean).ok().and_then(|v| String::from_utf8(v).ok())
        }
        Tool::UrlEncode => Some(
            s.bytes()
                .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
                .collect(),
        ),
        Tool::UrlDecode => {
            let bytes = s.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%' && i + 2 < bytes.len() {
                    let h = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16).ok()?;
                    out.push(h);
                    i += 3;
                } else {
                    out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
                    i += 1;
                }
            }
            String::from_utf8(out).ok()
        }
    });
    if !ok {
        beep();
    }
}

pub fn hash(mtm: MainThreadMarker, kind: isize) {
    use md5::Digest as _;
    let Some(c) = ctx(mtm) else { return };
    let data = if c.a == c.b { c.text.as_str() } else { &c.text[c.a..c.b] };
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let (name, value) = match kind {
        0 => ("MD5", hex(&md5::Md5::digest(data.as_bytes()))),
        1 => ("SHA-1", hex(&sha1::Sha1::digest(data.as_bytes()))),
        2 => ("SHA-256", hex(&sha2::Sha256::digest(data.as_bytes()))),
        _ => ("SHA-512", hex(&sha2::Sha512::digest(data.as_bytes()))),
    };
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    unsafe { pb.setString_forType(&NSString::from_str(&value), NSPasteboardTypeString) };
    let scope = if c.a == c.b { "documento completo" } else { "selección" };
    doc::alert(mtm, &format!("{name} ({scope}, UTF-8)"), &format!("{value}\n\nCopiado al portapapeles."));
}

pub fn insert_date(mtm: MainThreadMarker) {
    let Some(c) = ctx(mtm) else { return };
    let f = NSDateFormatter::new();
    f.setDateFormat(Some(&NSString::from_str("yyyy-MM-dd HH:mm:ss")));
    let s = f.stringFromDate(&NSDate::now()).to_string();
    c.replace(c.a, c.b, &s, c.a + s.len(), c.a + s.len());
}

/// Diálogo con un campo de texto. Devuelve None si se cancela.
pub fn prompt(mtm: MainThreadMarker, title: &str, msg: &str, default: &str) -> Option<String> {
    let a = NSAlert::new(mtm);
    a.setMessageText(&NSString::from_str(title));
    a.setInformativeText(&NSString::from_str(msg));
    let field = NSTextField::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(280.0, 24.0)));
    field.setStringValue(&NSString::from_str(default));
    a.setAccessoryView(Some(&field));
    a.addButtonWithTitle(&NSString::from_str("Aceptar"));
    a.addButtonWithTitle(&NSString::from_str("Cancelar"));
    a.window().setInitialFirstResponder(Some(&field));
    (a.runModal() == 1000).then(|| field.stringValue().to_string())
}

pub fn go_to_line(mtm: MainThreadMarker) {
    let Some(d) = doc::key(mtm) else { return };
    let total = d.lines.borrow().len();
    let current = d.line_of(d.view.selectedRange().location) + 1;
    let Some(s) = prompt(mtm, "Ir a la línea", &format!("Número de línea (1 – {total}):"), &current.to_string()) else { return };
    let Ok(n) = s.trim().parse::<usize>() else { return };
    let start = d.lines.borrow()[n.clamp(1, total) - 1];
    let r = NSRange::new(start, 0);
    d.view.setSelectedRange(r);
    d.view.scrollRangeToVisible(r);
    d.window.makeFirstResponder(Some(&d.view));
}

// ---------- Macros ----------

#[derive(Clone)]
pub enum Step {
    Text(String),
    Cmd(Sel),
}

pub fn recording() -> bool {
    RECORDING.with(|r| r.get())
}

pub fn toggle_recording() {
    let now = !recording();
    if now {
        MACRO.with(|m| m.borrow_mut().clear());
    }
    RECORDING.with(|r| r.set(now));
}

pub fn record_text(s: &str) {
    if recording() && !SUPPRESS.with(|x| x.get()) && !s.is_empty() {
        MACRO.with(|m| m.borrow_mut().push(Step::Text(s.to_string())));
    }
}

pub fn record_cmd(sel: Sel) {
    if recording() && !SUPPRESS.with(|x| x.get()) {
        MACRO.with(|m| m.borrow_mut().push(Step::Cmd(sel)));
    }
}

pub fn play_macro(mtm: MainThreadMarker, times: usize) {
    if recording() {
        RECORDING.with(|r| r.set(false));
    }
    let steps = MACRO.with(|m| m.borrow().clone());
    let Some(d) = doc::key(mtm) else { return };
    if steps.is_empty() {
        beep();
        return;
    }
    for _ in 0..times {
        for s in &steps {
            match s {
                Step::Text(t) => unsafe {
                    d.view.insertText_replacementRange(&NSString::from_str(t), d.view.selectedRange());
                },
                Step::Cmd(sel) => unsafe { NSTextInputClient::doCommandBySelector(&*d.view, *sel) },
            }
        }
    }
}

pub fn play_macro_n(mtm: MainThreadMarker) {
    if let Some(s) = prompt(mtm, "Ejecutar macro varias veces", "Número de repeticiones:", "10") {
        if let Ok(n) = s.trim().parse::<usize>() {
            play_macro(mtm, n.min(100_000));
        }
    }
}

/// Palabras del documento + palabras clave del lenguaje que empiezan por `partial`.
pub fn completions(d: &Doc, partial: &str) -> Vec<String> {
    if partial.is_empty() {
        return Vec::new();
    }
    let mut set: std::collections::BTreeSet<String> =
        lang::all()[d.lang.get()].keywords.iter().filter(|k| k.starts_with(partial)).map(|k| k.to_string()).collect();
    let text = d.text();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if w.len() > partial.len() && w.starts_with(partial) {
            set.insert(w.to_string());
            if set.len() > 500 {
                break;
            }
        }
    }
    set.remove(partial);
    set.into_iter().collect()
}
