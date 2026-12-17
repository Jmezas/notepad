use crate::doc;
use crate::ops::{self, Ctx};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSControlStateValueOn, NSModalResponseOK, NSOpenPanel,
    NSPanel, NSPopUpButton, NSTextField, NSView, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};
use regex::{Captures, Regex, RegexBuilder};
use std::cell::RefCell;
use std::path::PathBuf;

struct Ui {
    panel: Retained<NSPanel>,
    find: Retained<NSTextField>,
    replace: Retained<NSTextField>,
    mode: Retained<NSPopUpButton>,
    case: Retained<NSButton>,
    word: Retained<NSButton>,
    wrap: Retained<NSButton>,
    in_sel: Retained<NSButton>,
    message: Retained<NSTextField>,
}

thread_local! {
    static UI: RefCell<Option<std::rc::Rc<Ui>>> = const { RefCell::new(None) };
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn label(mtm: MainThreadMarker, parent: &NSView, text: &str, frame: NSRect) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    l.setFrame(frame);
    parent.addSubview(&l);
    l
}

fn ui(mtm: MainThreadMarker, target: &AnyObject) -> std::rc::Rc<Ui> {
    if let Some(u) = UI.with(|u| u.borrow().clone()) {
        return u;
    }
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        mtm.alloc(),
        rect(0.0, 0.0, 560.0, 230.0),
        NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::UtilityWindow,
        NSBackingStoreType::Buffered,
        false,
    );
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setTitle(&NSString::from_str("Buscar y reemplazar"));
    panel.setFloatingPanel(true);
    panel.setHidesOnDeactivate(true);
    let v = panel.contentView().unwrap();

    label(mtm, &v, "Buscar:", rect(12.0, 192.0, 90.0, 20.0));
    let find = NSTextField::initWithFrame(mtm.alloc(), rect(104.0, 190.0, 440.0, 24.0));
    v.addSubview(&find);
    label(mtm, &v, "Reemplazar:", rect(12.0, 160.0, 90.0, 20.0));
    let replace = NSTextField::initWithFrame(mtm.alloc(), rect(104.0, 158.0, 440.0, 24.0));
    v.addSubview(&replace);
    unsafe {
        find.setTarget(Some(target));
        find.setAction(Some(sel!(findNext:)));
        replace.setTarget(Some(target));
        replace.setAction(Some(sel!(findNext:)));
    }

    label(mtm, &v, "Modo:", rect(12.0, 126.0, 90.0, 20.0));
    let mode = NSPopUpButton::initWithFrame_pullsDown(mtm.alloc(), rect(100.0, 120.0, 260.0, 28.0), false);
    for t in ["Normal", "Extendido (\\n, \\r, \\t, \\0)", "Expresión regular"] {
        mode.addItemWithTitle(&NSString::from_str(t));
    }
    v.addSubview(&mode);

    let check = |t: &str, x: f64, y: f64, w: f64| {
        let b = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::from_str(t), None, None, mtm) };
        b.setFrame(rect(x, y, w, 22.0));
        v.addSubview(&b);
        b
    };
    let case = check("Mayúsculas/minúsculas", 104.0, 92.0, 190.0);
    let word = check("Palabra completa", 300.0, 92.0, 160.0);
    let wrap = check("Búsqueda circular", 104.0, 68.0, 190.0);
    wrap.setState(NSControlStateValueOn);
    let in_sel = check("Solo en la selección (Reemplazar todo)", 300.0, 68.0, 250.0);

    let message = label(mtm, &v, "", rect(12.0, 44.0, 530.0, 18.0));

    let buttons = [
        ("Anterior", sel!(findPrev:)),
        ("Siguiente", sel!(findNext:)),
        ("Contar", sel!(findCount:)),
        ("Reemplazar", sel!(replaceOne:)),
        ("Reemplazar todo", sel!(replaceAll:)),
    ];
    let mut x = 10.0;
    for (t, s) in buttons {
        let b = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t), Some(target), Some(s), mtm) };
        let w = if t.len() > 12 { 130.0 } else { 100.0 };
        b.setFrame(rect(x, 10.0, w, 30.0));
        v.addSubview(&b);
        x += w + 4.0;
    }

    let u = std::rc::Rc::new(Ui { panel, find, replace, mode, case, word, wrap, in_sel, message });
    UI.with(|x| *x.borrow_mut() = Some(u.clone()));
    u.panel.center();
    u
}

pub fn show(mtm: MainThreadMarker, target: &AnyObject) {
    let u = ui(mtm, target);
    if let Some(c) = ops::ctx(mtm) {
        let s = &c.text[c.a..c.b];
        if !s.is_empty() && s.len() < 300 && !s.contains('\n') {
            u.find.setStringValue(&NSString::from_str(s));
        }
    }
    u.message.setStringValue(&NSString::from_str(""));
    u.panel.makeKeyAndOrderFront(None);
    u.panel.makeFirstResponder(Some(&u.find));
    unsafe { u.find.selectText(None) };
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Plantilla de reemplazo estilo Notepad++ (\1, \n, \t) -> sintaxis de `regex` (${1}).
fn regex_template(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(d) if d.is_ascii_digit() => out.push_str(&format!("${{{d}}}")),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

fn on(b: &NSButton) -> bool {
    b.state() == NSControlStateValueOn
}

fn say(u: &Ui, msg: &str) {
    u.message.setStringValue(&NSString::from_str(msg));
}

fn build(u: &Ui) -> Option<Regex> {
    let raw = u.find.stringValue().to_string();
    if raw.is_empty() {
        say(u, "Escribe el texto a buscar.");
        return None;
    }
    let mode = u.mode.indexOfSelectedItem();
    let mut pat = match mode {
        0 => regex::escape(&raw),
        1 => regex::escape(&unescape(&raw)),
        _ => raw,
    };
    if on(&u.word) {
        pat = format!(r"\b(?:{pat})\b");
    }
    match RegexBuilder::new(&pat).case_insensitive(!on(&u.case)).multi_line(true).build() {
        Ok(r) => Some(r),
        Err(e) => {
            say(u, &format!("Expresión regular no válida: {}", e.to_string().lines().last().unwrap_or("")));
            None
        }
    }
}

fn replacement(u: &Ui, caps: &Captures) -> String {
    let raw = u.replace.stringValue().to_string();
    match u.mode.indexOfSelectedItem() {
        0 => raw,
        1 => unescape(&raw),
        _ => {
            let mut dst = String::new();
            caps.expand(&regex_template(&raw), &mut dst);
            dst
        }
    }
}

fn select(c: &Ctx, a: usize, b: usize) {
    let s = ops::u16_at(&c.text, a);
    let r = NSRange::new(s, ops::u16_at(&c.text, b) - s);
    c.d.view.setSelectedRange(r);
    c.d.view.scrollRangeToVisible(r);
    c.d.view.showFindIndicatorForRange(r);
}

fn current() -> Option<std::rc::Rc<Ui>> {
    UI.with(|u| u.borrow().clone())
}

pub fn find(mtm: MainThreadMarker, backwards: bool) -> bool {
    let Some(u) = current() else { return false };
    let (Some(re), Some(c)) = (build(&u), ops::ctx(mtm)) else { return false };
    let t = &c.text;
    let found = if backwards {
        re.find_iter(t).filter(|m| m.end() <= c.a && m.start() < c.a).last().or_else(|| {
            if on(&u.wrap) { re.find_iter(t).last() } else { None }
        })
    } else {
        let mut start = c.b;
        if c.a == c.b {
            if let Some(m) = re.find_at(t, start) {
                if m.is_empty() && m.start() == start {
                    start += t[start..].chars().next().map_or(1, |ch| ch.len_utf8());
                }
            }
        }
        (start <= t.len()).then(|| re.find_at(t, start)).flatten().or_else(|| if on(&u.wrap) { re.find(t) } else { None })
    };
    match found {
        Some(m) => {
            say(&u, "");
            select(&c, m.start(), m.end());
            true
        }
        None => {
            say(&u, "No se encontró.");
            objc2_app_kit::NSBeep();
            false
        }
    }
}

pub fn count(mtm: MainThreadMarker) {
    let Some(u) = current() else { return };
    let (Some(re), Some(c)) = (build(&u), ops::ctx(mtm)) else { return };
    let n = re.find_iter(&c.text).count();
    say(&u, &format!("{n} coincidencias."));
}

pub fn replace_one(mtm: MainThreadMarker) {
    let Some(u) = current() else { return };
    let (Some(re), Some(c)) = (build(&u), ops::ctx(mtm)) else { return };
    if c.a != c.b {
        if let Some(caps) = re.captures_at(&c.text, c.a) {
            let m = caps.get(0).unwrap();
            if m.start() == c.a && m.end() == c.b {
                let rep = replacement(&u, &caps);
                c.replace(c.a, c.b, &rep, c.a + rep.len(), c.a + rep.len());
            }
        }
    }
    find(mtm, false);
}

pub fn replace_all(mtm: MainThreadMarker) {
    let Some(u) = current() else { return };
    let (Some(re), Some(c)) = (build(&u), ops::ctx(mtm)) else { return };
    let (a, b) = if on(&u.in_sel) && c.a != c.b { (c.a, c.b) } else { (0, c.text.len()) };
    let region = &c.text[a..b];
    let mut n = 0;
    let out = re.replace_all(region, |caps: &Captures| {
        n += 1;
        replacement(&u, caps)
    });
    if n == 0 {
        say(&u, "No se encontró.");
        return;
    }
    let out = out.into_owned();
    c.replace(a, b, &out, a, a);
    say(&u, &format!("{n} reemplazos."));
}

// ---------- Buscar en archivos ----------

pub fn find_in_files(mtm: MainThreadMarker, delegate: &crate::Delegate) {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setMessage(Some(&NSString::from_str("Elige la carpeta donde buscar")));
    if panel.runModal() != NSModalResponseOK {
        return;
    }
    let Some(dir) = panel.URL().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string())) else { return };
    let Some(query) = ops::prompt(mtm, "Buscar en archivos", "Texto o expresión regular (sin distinguir mayúsculas):", "") else { return };
    if query.is_empty() {
        return;
    }
    let filter = ops::prompt(mtm, "Filtro de archivos", "Extensiones separadas por espacio (vacío = todas):", "").unwrap_or_default();
    let exts: Vec<String> = filter.split_whitespace().map(|e| e.trim_start_matches("*.").trim_start_matches('.').to_lowercase()).collect();
    let re = match RegexBuilder::new(&query).case_insensitive(true).build() {
        Ok(r) => r,
        Err(_) => Regex::new(&format!("(?i){}", regex::escape(&query))).unwrap(),
    };

    let mut out = format!("Buscar \"{}\" en {}\n\n", query, dir.display());
    let (mut hits, mut files) = (0usize, 0usize);
    let walker = walkdir::WalkDir::new(&dir).into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        e.depth() == 0 || !(n.starts_with('.') || n == "node_modules" || n == "target")
    });
    'outer: for entry in walker.flatten() {
        if !entry.file_type().is_file() || entry.metadata().map(|m| m.len() > 5_000_000).unwrap_or(true) {
            continue;
        }
        let p = entry.path();
        if !exts.is_empty() {
            let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !exts.contains(&e) {
                continue;
            }
        }
        let Ok(bytes) = std::fs::read(p) else { continue };
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let mut header = false;
        for (i, line) in text.lines().enumerate() {
            if re.is_match(line) {
                if !header {
                    out += &format!("{}\n", p.display());
                    header = true;
                    files += 1;
                }
                out += &format!("  {}: {}\n", i + 1, line.trim());
                hits += 1;
                if hits >= 10_000 {
                    out += "\n(Se alcanzó el límite de 10.000 resultados)\n";
                    break 'outer;
                }
            }
        }
    }
    out += &format!("\n{hits} coincidencias en {files} archivos.\n");
    let d = doc::new_window(mtm, delegate, None);
    ops::suppress(|| d.view.setString(&NSString::from_str(&out)));
    d.reset_colors();
    d.changed();
}
