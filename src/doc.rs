use crate::files::{self, Eol};
use crate::lang;
use crate::ruler::LineRuler;
use crate::Delegate;
use encoding_rs::{Encoding, MACINTOSH, UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1252};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAlert, NSApplication, NSColor, NSAutoresizingMaskOptions, NSBackingStoreType, NSFont, NSFontWeightRegular,
    NSScrollView, NSTextView, NSView, NSWindow, NSWindowOrderingMode, NSWindowStyleMask, NSWindowTabbingMode,
};
use objc2_foundation::{NSNotificationCenter, NSPoint, NSRange, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub struct Doc {
    pub window: Retained<NSWindow>,
    pub view: Retained<NSTextView>,
    pub scroll: Retained<NSScrollView>,
    pub ruler: Retained<LineRuler>,
    pub root: Retained<NSView>,
    pub ruler_w: Cell<f64>,
    pub path: RefCell<Option<PathBuf>>,
    pub encoding: Cell<&'static Encoding>,
    pub eol: Cell<Eol>,
    pub lang: Cell<usize>,
    pub wrap: Cell<bool>,
    pub font_size: Cell<f64>,
    /// Inicio (UTF-16) de cada línea.
    pub lines: RefCell<Vec<usize>>,
    pub needs_highlight: Cell<bool>,
    n: usize,
}

thread_local! {
    static DOCS: RefCell<Vec<Rc<Doc>>> = const { RefCell::new(Vec::new()) };
    static COUNTER: Cell<usize> = const { Cell::new(0) };
}

pub const ENCODINGS: [&Encoding; 5] = [UTF_8, UTF_16LE, UTF_16BE, WINDOWS_1252, MACINTOSH];

pub fn ptr<T: Message>(r: &T) -> *const AnyObject {
    r as *const T as *const AnyObject
}

pub fn all() -> Vec<Rc<Doc>> {
    DOCS.with(|d| d.borrow().clone())
}

fn find(f: impl Fn(&Doc) -> bool) -> Option<Rc<Doc>> {
    DOCS.with(|d| d.borrow().iter().find(|x| f(x)).cloned())
}

pub fn by_view(view: *const AnyObject) -> Option<Rc<Doc>> {
    find(|d| ptr(&*d.view) == view)
}

pub fn by_window(window: *const AnyObject) -> Option<Rc<Doc>> {
    find(|d| ptr(&*d.window) == window)
}

pub fn by_ruler(ruler: *const AnyObject) -> Option<Rc<Doc>> {
    find(|d| ptr(&*d.ruler) == ruler)
}

/// Documento de la ventana activa.
pub fn key(mtm: MainThreadMarker) -> Option<Rc<Doc>> {
    let app = NSApplication::sharedApplication(mtm);
    let w = app.keyWindow().or_else(|| app.mainWindow())?;
    by_window(ptr(&*w))
}

impl Doc {
    pub fn text(&self) -> String {
        self.view.string().to_string()
    }

    pub fn name(&self) -> String {
        match &*self.path.borrow() {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            None => format!("Sin título {}", self.n),
        }
    }

    pub fn is_edited(&self) -> bool {
        self.window.isDocumentEdited()
    }

    pub fn rebuild_lines(&self) {
        let text = self.view.string();
        let mut lines = vec![0];
        let mut i = 0usize;
        for u in text.to_string().encode_utf16() {
            i += 1;
            if u == 10 {
                lines.push(i);
            }
        }
        *self.lines.borrow_mut() = lines;
    }

    pub fn line_of(&self, loc: usize) -> usize {
        let lines = self.lines.borrow();
        lines.partition_point(|&s| s <= loc).saturating_sub(1)
    }

    pub fn refresh_title(&self) {
        let sel = self.view.selectedRange();
        let line = self.line_of(sel.location);
        let col = sel.location - self.lines.borrow().get(line).copied().unwrap_or(0) + 1;
        let mut t = format!("{} — Ln {}, Col {}", self.name(), line + 1, col);
        if sel.length > 0 {
            t += &format!(" (Sel {})", sel.length);
        }
        t += &format!(
            " · {} · {} · {}",
            lang::all()[self.lang.get()].name,
            self.encoding.get().name(),
            self.eol.get().label()
        );
        self.window.setTitle(&NSString::from_str(&t));
        if let Some(p) = &*self.path.borrow() {
            self.window.setRepresentedFilename(&NSString::from_str(&p.to_string_lossy()));
        }
    }

    /// Colores dinámicos del sistema: se adaptan a modo claro y oscuro.
    pub fn reset_colors(&self) {
        self.view.setTextColor(Some(&NSColor::textColor()));
    }

    pub fn apply_font(&self) {
        let font = unsafe { NSFont::monospacedSystemFontOfSize_weight(self.font_size.get(), NSFontWeightRegular) };
        self.view.setFont(Some(&font));
        self.update_ruler();
    }

    /// Reparte el ancho entre la regla de números de línea y el área de texto.
    pub fn layout(&self) {
        let b = self.root.bounds();
        let t = if self.ruler.isHidden() { 0.0 } else { self.ruler_w.get() };
        self.ruler.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(t, b.size.height)));
        self.scroll.setFrame(NSRect::new(NSPoint::new(t, 0.0), NSSize::new((b.size.width - t).max(0.0), b.size.height)));
    }

    pub fn update_ruler(&self) {
        let w = LineRuler::needed_width(self);
        if (w - self.ruler_w.get()).abs() > 0.5 {
            self.ruler_w.set(w);
            self.layout();
        }
    }

    pub fn apply_wrap(&self) {
        let Some(c) = (unsafe { self.view.textContainer() }) else { return };
        if self.wrap.get() {
            let w = self.scroll.contentSize().width;
            self.view.setHorizontallyResizable(false);
            self.view.setFrameSize(NSSize::new(w, self.view.frame().size.height));
            c.setContainerSize(NSSize::new(w, 10_000_000.0));
            c.setWidthTracksTextView(true);
        } else {
            c.setWidthTracksTextView(false);
            c.setContainerSize(NSSize::new(10_000_000.0, 10_000_000.0));
            self.view.setHorizontallyResizable(true);
        }
        self.view.sizeToFit();
    }

    pub fn changed(&self) {
        self.rebuild_lines();
        self.update_ruler();
        self.ruler.setNeedsDisplay(true);
        self.needs_highlight.set(true);
        self.refresh_title();
    }
}

pub fn alert(mtm: MainThreadMarker, head: &str, body: &str) {
    let a = NSAlert::new(mtm);
    a.setMessageText(&NSString::from_str(head));
    a.setInformativeText(&NSString::from_str(body));
    a.runModal();
}

pub fn new_window(mtm: MainThreadMarker, delegate: &Delegate, opened: Option<(Option<PathBuf>, files::Opened)>) -> Rc<Doc> {
    let n = COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1000.0, 700.0));
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(mtm.alloc(), frame, style, NSBackingStoreType::Buffered, false)
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTabbingIdentifier(&NSString::from_str("Bloc"));
    window.setTabbingMode(NSWindowTabbingMode::Preferred);
    window.setDelegate(Some(ProtocolObject::from_ref(delegate)));

    let scroll = NSScrollView::initWithFrame(mtm.alloc(), frame);
    scroll.setHasVerticalScroller(true);
    scroll.setHasHorizontalScroller(true);
    scroll.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);

    let view = NSTextView::initWithFrame(mtm.alloc(), frame);
    view.setRichText(false);
    view.setImportsGraphics(false);
    view.setAllowsUndo(true);
    view.setUsesFindBar(true);
    view.setIncrementalSearchingEnabled(true);
    view.setAutomaticQuoteSubstitutionEnabled(false);
    view.setAutomaticDashSubstitutionEnabled(false);
    view.setAutomaticTextReplacementEnabled(false);
    view.setAutomaticSpellingCorrectionEnabled(false);
    view.setContinuousSpellCheckingEnabled(false);
    view.setSmartInsertDeleteEnabled(false);
    view.setDrawsBackground(true);
    view.setBackgroundColor(&NSColor::textBackgroundColor());
    view.setInsertionPointColor(Some(&NSColor::textColor()));
    view.setTextColor(Some(&NSColor::textColor()));
    view.setVerticallyResizable(true);
    view.setMinSize(NSSize::new(0.0, 0.0));
    view.setMaxSize(NSSize::new(10_000_000.0, 10_000_000.0));
    view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    view.setTextContainerInset(NSSize::new(4.0, 4.0));
    if let Some(lm) = unsafe { view.layoutManager() } {
        lm.setAllowsNonContiguousLayout(true);
    }
    view.setDelegate(Some(ProtocolObject::from_ref(delegate)));
    scroll.setDocumentView(Some(&view));

    let ruler = LineRuler::new(mtm);
    ruler.setHidden(!crate::prefs::line_numbers());
    ruler.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
    scroll.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    let root = NSView::initWithFrame(mtm.alloc(), frame);
    root.addSubview(&ruler);
    root.addSubview(&scroll);
    window.setContentView(Some(&root));
    let clip = scroll.contentView();
    clip.setPostsBoundsChangedNotifications(true);
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            delegate.as_ref(),
            objc2::sel!(clipChanged:),
            Some(objc2_app_kit::NSViewBoundsDidChangeNotification),
            Some(&clip),
        );
    }

    let (path, encoding, eol, text) = match opened {
        Some((p, o)) => (p, o.encoding, o.eol, o.text),
        None => (None, UTF_8, Eol::Lf, String::new()),
    };
    let lang_idx = lang::detect(path.as_deref(), &text);
    let doc = Rc::new(Doc {
        window: window.clone(),
        view: view.clone(),
        scroll: scroll.clone(),
        ruler: ruler.clone(),
        root: root.clone(),
        ruler_w: Cell::new(40.0),
        path: RefCell::new(path),
        encoding: Cell::new(encoding),
        eol: Cell::new(eol),
        lang: Cell::new(lang_idx),
        wrap: Cell::new(crate::prefs::word_wrap()),
        font_size: Cell::new(crate::prefs::font_size()),
        lines: RefCell::new(vec![0]),
        needs_highlight: Cell::new(false),
        n,
    });
    DOCS.with(|d| d.borrow_mut().push(doc.clone()));

    doc.apply_font();
    doc.layout();
    doc.apply_wrap();
    if let Some(lm) = unsafe { view.layoutManager() } {
        lm.setShowsInvisibleCharacters(crate::prefs::invisibles());
    }
    crate::ops::suppress(|| view.setString(&NSString::from_str(&text)));
    doc.reset_colors();
    view.setSelectedRange(NSRange::new(0, 0));
    doc.changed();
    lang::highlight(&doc);

    let app = NSApplication::sharedApplication(mtm);
    match app.keyWindow().filter(|k| by_window(ptr(&**k)).is_some()) {
        Some(k) => k.addTabbedWindow_ordered(&window, NSWindowOrderingMode::Above),
        None => window.center(),
    }
    window.makeKeyAndOrderFront(None);
    window.makeFirstResponder(Some(&view));
    doc
}

pub fn open_path(mtm: MainThreadMarker, delegate: &Delegate, path: PathBuf) {
    if let Some(d) = find(|d| d.path.borrow().as_ref() == Some(&path)) {
        d.window.makeKeyAndOrderFront(None);
        return;
    }
    match files::read(&path) {
        Ok(o) => {
            let blank = DOCS.with(|d| {
                let d = d.borrow();
                (d.len() == 1 && d[0].path.borrow().is_none() && !d[0].is_edited() && d[0].view.string().length() == 0)
                    .then(|| d[0].clone())
            });
            new_window(mtm, delegate, Some((Some(path), o)));
            if let Some(b) = blank {
                b.window.close();
            }
        }
        Err(e) => alert(mtm, "No se pudo abrir el archivo", &e),
    }
}

pub fn forget(window: *const AnyObject) {
    DOCS.with(|d| d.borrow_mut().retain(|x| ptr(&*x.window) != window));
}

pub fn save(mtm: MainThreadMarker, d: &Doc, as_new: bool) -> bool {
    let current = d.path.borrow().clone();
    let path = match (current, as_new) {
        (Some(p), false) => p,
        (p, _) => {
            let name = p.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
            match crate::save_panel(mtm, name.as_deref().unwrap_or("Sin título.txt")) {
                Some(p) => PathBuf::from(p),
                None => return false,
            }
        }
    };
    if let Err(e) = files::write(&path, &d.text(), d.encoding.get(), d.eol.get()) {
        alert(mtm, "No se pudo guardar", &e);
        return false;
    }
    let was_plain = d.lang.get() == 0;
    *d.path.borrow_mut() = Some(path.clone());
    d.window.setDocumentEdited(false);
    if was_plain {
        d.lang.set(lang::detect(Some(&path), ""));
        lang::highlight(d);
    }
    d.refresh_title();
    true
}

/// Pregunta si guardar un documento con cambios. Devuelve false si el usuario cancela.
pub fn confirm_close(mtm: MainThreadMarker, d: &Doc) -> bool {
    if !d.is_edited() {
        return true;
    }
    d.window.makeKeyAndOrderFront(None);
    let a = NSAlert::new(mtm);
    a.setMessageText(&NSString::from_str(&format!("¿Guardar los cambios de \"{}\"?", d.name())));
    a.setInformativeText(&NSString::from_str("Si no los guardas, se perderán."));
    a.addButtonWithTitle(&NSString::from_str("Guardar"));
    a.addButtonWithTitle(&NSString::from_str("No guardar"));
    a.addButtonWithTitle(&NSString::from_str("Cancelar"));
    match a.runModal() {
        1000 => save(mtm, d, false),
        1001 => true,
        _ => false,
    }
}

fn support_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/Bloc"))
}

/// Instantánea de sesión (como Notepad++): guarda las pestañas abiertas y una copia
/// del contenido sin guardar, sin preguntar nada al salir.
/// Formato por línea: ruta \t copia \t codificación \t fin de línea \t lenguaje.
pub fn save_session() {
    let docs = all();
    if docs.is_empty() {
        return;
    }
    let Some(dir) = support_dir() else { return };
    let backups = dir.join("backup");
    let _ = std::fs::remove_dir_all(&backups);
    let _ = std::fs::create_dir_all(&backups);
    let mut lines = Vec::new();
    for (i, d) in docs.iter().enumerate() {
        let path = d.path.borrow().as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let text = d.text();
        let needs_backup = d.is_edited() || (path.is_empty() && !text.is_empty());
        if path.is_empty() && !needs_backup {
            continue;
        }
        let backup = if needs_backup {
            let name = format!("{i}.txt");
            if std::fs::write(backups.join(&name), &text).is_err() {
                continue;
            }
            name
        } else {
            String::new()
        };
        lines.push(format!("{path}\t{backup}\t{}\t{}\t{}", d.encoding.get().name(), d.eol.get().label(), d.lang.get()));
    }
    let _ = std::fs::write(dir.join("session.txt"), lines.join("\n"));
}

/// Restaura la sesión guardada. Devuelve cuántas pestañas abrió.
pub fn restore_session(mtm: MainThreadMarker, delegate: &Delegate) -> usize {
    let Some(dir) = support_dir() else { return 0 };
    let Ok(content) = std::fs::read_to_string(dir.join("session.txt")) else { return 0 };
    let mut n = 0;
    for line in content.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let path = (!f[0].is_empty()).then(|| PathBuf::from(f[0]));
        let backup = f.get(1).filter(|b| !b.is_empty()).map(|b| dir.join("backup").join(b));
        match backup.and_then(|b| std::fs::read_to_string(b).ok()) {
            Some(text) => {
                let o = files::Opened {
                    text,
                    encoding: f.get(2).and_then(|e| Encoding::for_label(e.as_bytes())).unwrap_or(UTF_8),
                    eol: Eol::from_label(f.get(3).copied().unwrap_or("LF")),
                };
                let d = new_window(mtm, delegate, Some((path, o)));
                if let Some(l) = f.get(4).and_then(|l| l.parse::<usize>().ok()).filter(|l| *l < lang::all().len()) {
                    d.lang.set(l);
                    lang::highlight(&d);
                    d.refresh_title();
                }
                d.window.setDocumentEdited(true);
                n += 1;
            }
            None => {
                if let Some(p) = path.filter(|p| p.exists()) {
                    open_path(mtm, delegate, p);
                    n += 1;
                }
            }
        }
    }
    n
}
