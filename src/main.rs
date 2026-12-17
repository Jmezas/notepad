mod doc;
mod files;
mod find;
mod lang;
mod menu;
mod ops;
mod prefs;
mod ruler;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSApplicationTerminateReply, NSMenuItem,
    NSModalResponseOK, NSOpenPanel, NSSavePanel, NSTextDelegate, NSTextInputClient, NSTextView, NSTextViewDelegate, NSWindow,
    NSWindowDelegate,
};
use objc2_foundation::{NSArray, NSNotification, NSObject, NSRange, NSString, NSURL};
use std::path::PathBuf;

fn tag(sender: Option<&AnyObject>) -> isize {
    sender
        .and_then(|s| s.downcast_ref::<NSMenuItem>())
        .map(|m| m.tag())
        .unwrap_or(0)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlocDelegate"]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish(&self, _n: &NSNotification) {
            let mtm = self.mtm();
            doc::restore_session(mtm, self);
            if doc::all().is_empty() {
                doc::new_window(mtm, self, None);
            }
            NSApplication::sharedApplication(mtm).activate();
        }

        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            for url in urls {
                if let Some(p) = url.path() {
                    doc::open_path(self.mtm(), self, PathBuf::from(p.to_string()));
                }
            }
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _app: &NSApplication) -> NSApplicationTerminateReply {
            // Como Notepad++: al salir no se pregunta; lo no guardado queda en la sesión.
            doc::save_session();
            NSApplicationTerminateReply::TerminateNow
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminate_after_last(&self, _app: &NSApplication) -> bool {
            true
        }
    }

    unsafe impl NSTextDelegate for Delegate {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, n: &NSNotification) {
            let Some(obj) = n.object() else { return };
            if let Some(d) = doc::by_view(&*obj as *const AnyObject) {
                d.window.setDocumentEdited(true);
                d.changed();
                self.schedule_highlight();
            }
        }
    }

    unsafe impl NSTextViewDelegate for Delegate {
        #[unsafe(method(textViewDidChangeSelection:))]
        fn selection_changed(&self, n: &NSNotification) {
            let Some(obj) = n.object() else { return };
            if let Some(d) = doc::by_view(&*obj as *const AnyObject) {
                lang::smart_highlight(&d);
                d.refresh_title();
                d.ruler.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(textView:shouldChangeTextInRange:replacementString:))]
        fn should_change(&self, _tv: &NSTextView, _r: NSRange, s: Option<&NSString>) -> bool {
            if let Some(s) = s {
                ops::record_text(&s.to_string());
            }
            true
        }

        #[unsafe(method(textView:doCommandBySelector:))]
        fn do_command(&self, tv: &NSTextView, cmd: Sel) -> bool {
            self.do_command_impl(tv, cmd)
        }

        #[unsafe(method_id(textView:completions:forPartialWordRange:indexOfSelectedItem:))]
        fn completions(&self, tv: &NSTextView, _words: &NSArray<NSString>, range: NSRange, _index: *mut isize) -> Retained<NSArray<NSString>> {
            completions_impl(tv, range)
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, w: &NSWindow) -> bool {
            should_close(self.mtm(), w)
        }

        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, n: &NSNotification) {
            if let Some(obj) = n.object() {
                doc::forget(&*obj as *const AnyObject);
            }
        }
    }

    impl Delegate {
        // ----- Archivo -----
        #[unsafe(method(newDoc:))]
        fn new_doc(&self, _s: Option<&AnyObject>) {
            doc::new_window(self.mtm(), self, None);
        }

        #[unsafe(method(newWindowForTab:))]
        fn new_tab(&self, _s: Option<&AnyObject>) {
            doc::new_window(self.mtm(), self, None);
        }

        #[unsafe(method(openDoc:))]
        fn open_doc(&self, _s: Option<&AnyObject>) {
            let mtm = self.mtm();
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setAllowsMultipleSelection(true);
            if panel.runModal() == NSModalResponseOK {
                for url in panel.URLs() {
                    if let Some(path) = url.path() {
                        doc::open_path(mtm, self, PathBuf::from(path.to_string()));
                    }
                }
            }
        }

        #[unsafe(method(reloadDoc:))]
        fn reload_doc(&self, _s: Option<&AnyObject>) {
            let mtm = self.mtm();
            let Some(d) = doc::key(mtm) else { return };
            let Some(path) = d.path.borrow().clone() else { return };
            if d.is_edited() && ops::prompt(mtm, "¿Recargar desde el disco?", "Se perderán los cambios sin guardar.", "").is_none() {
                return;
            }
            match files::read(&path) {
                Ok(o) => {
                    ops::suppress(|| d.view.setString(&NSString::from_str(&o.text)));
                    d.reset_colors();
                    d.encoding.set(o.encoding);
                    d.eol.set(o.eol);
                    d.window.setDocumentEdited(false);
                    d.changed();
                    lang::highlight(&d);
                }
                Err(e) => doc::alert(mtm, "No se pudo recargar", &e),
            }
        }

        #[unsafe(method(saveDoc:))]
        fn save_doc(&self, _s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                doc::save(self.mtm(), &d, false);
            }
        }

        #[unsafe(method(saveDocAs:))]
        fn save_doc_as(&self, _s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                doc::save(self.mtm(), &d, true);
            }
        }

        #[unsafe(method(saveAll:))]
        fn save_all(&self, _s: Option<&AnyObject>) {
            for d in doc::all() {
                if d.is_edited() && !doc::save(self.mtm(), &d, false) {
                    break;
                }
            }
        }

        // ----- Edición -----
        #[unsafe(method(lineOp:))]
        fn line_op(&self, s: Option<&AnyObject>) {
            let mtm = self.mtm();
            use ops::Sort::*;
            match tag(s) {
                0 => ops::duplicate(mtm),
                1 => ops::delete_lines(mtm),
                2 => ops::move_lines(mtm, true),
                3 => ops::move_lines(mtm, false),
                4 => ops::join_lines(mtm),
                10 => ops::lines_op(mtm, Asc),
                11 => ops::lines_op(mtm, Desc),
                12 => ops::lines_op(mtm, CaseInsensitive),
                13 => ops::lines_op(mtm, Numeric),
                14 => ops::lines_op(mtm, Reverse),
                15 => ops::lines_op(mtm, Unique),
                16 => ops::lines_op(mtm, RemoveEmpty),
                17 => ops::lines_op(mtm, TrimTrailing),
                18 => ops::lines_op(mtm, TrimLeading),
                19 => ops::lines_op(mtm, TabsToSpaces),
                20 => ops::lines_op(mtm, SpacesToTabs),
                _ => {}
            }
        }

        #[unsafe(method(caseOp:))]
        fn case_op(&self, s: Option<&AnyObject>) {
            use ops::Case::*;
            let c = match tag(s) {
                0 => Upper,
                1 => Lower,
                2 => Title,
                3 => Sentence,
                _ => Invert,
            };
            ops::convert_case(self.mtm(), c);
        }

        #[unsafe(method(toggleComment:))]
        fn toggle_comment(&self, _s: Option<&AnyObject>) {
            ops::toggle_comment(self.mtm());
        }

        #[unsafe(method(indentMore:))]
        fn indent_more(&self, _s: Option<&AnyObject>) {
            ops::indent(self.mtm(), true);
        }

        #[unsafe(method(indentLess:))]
        fn indent_less(&self, _s: Option<&AnyObject>) {
            ops::indent(self.mtm(), false);
        }

        #[unsafe(method(goToLine:))]
        fn go_to_line(&self, _s: Option<&AnyObject>) {
            ops::go_to_line(self.mtm());
        }

        #[unsafe(method(insertDate:))]
        fn insert_date(&self, _s: Option<&AnyObject>) {
            ops::insert_date(self.mtm());
        }

        // ----- Buscar -----
        #[unsafe(method(showFind:))]
        fn show_find(&self, _s: Option<&AnyObject>) {
            find::show(self.mtm(), self.as_ref());
        }

        #[unsafe(method(findNext:))]
        fn find_next(&self, _s: Option<&AnyObject>) {
            find::find(self.mtm(), false);
        }

        #[unsafe(method(findPrev:))]
        fn find_prev(&self, _s: Option<&AnyObject>) {
            find::find(self.mtm(), true);
        }

        #[unsafe(method(findCount:))]
        fn find_count(&self, _s: Option<&AnyObject>) {
            find::count(self.mtm());
        }

        #[unsafe(method(replaceOne:))]
        fn replace_one(&self, _s: Option<&AnyObject>) {
            find::replace_one(self.mtm());
        }

        #[unsafe(method(replaceAll:))]
        fn replace_all(&self, _s: Option<&AnyObject>) {
            find::replace_all(self.mtm());
        }

        #[unsafe(method(findInFiles:))]
        fn find_in_files(&self, _s: Option<&AnyObject>) {
            find::find_in_files(self.mtm(), self);
        }

        // ----- Ver -----
        #[unsafe(method(toggleWrap:))]
        fn toggle_wrap(&self, _s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                d.wrap.set(!d.wrap.get());
                prefs::set_word_wrap(d.wrap.get());
                d.apply_wrap();
            }
        }

        #[unsafe(method(toggleLineNumbers:))]
        fn toggle_line_numbers(&self, _s: Option<&AnyObject>) {
            let v = !prefs::line_numbers();
            prefs::set_line_numbers(v);
            for d in doc::all() {
                d.ruler.setHidden(!v);
                d.layout();
            }
        }

        #[unsafe(method(toggleInvisibles:))]
        fn toggle_invisibles(&self, _s: Option<&AnyObject>) {
            let v = !prefs::invisibles();
            prefs::set_invisibles(v);
            for d in doc::all() {
                if let Some(lm) = unsafe { d.view.layoutManager() } {
                    lm.setShowsInvisibleCharacters(v);
                    lm.setShowsControlCharacters(v);
                }
                d.view.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(zoom:))]
        fn zoom(&self, s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                let size = match tag(s) {
                    1 => d.font_size.get() + 1.0,
                    -1 => d.font_size.get() - 1.0,
                    _ => 13.0,
                }
                .clamp(8.0, 48.0);
                d.font_size.set(size);
                prefs::set_font_size(size);
                d.apply_font();
                d.ruler.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(alwaysOnTop:))]
        fn always_on_top(&self, _s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                let level = if d.window.level() > 0 { 0 } else { 3 };
                d.window.setLevel(level);
            }
        }

        // ----- Codificación / fin de línea / lenguaje -----
        #[unsafe(method(setEncoding:))]
        fn set_encoding(&self, s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                d.encoding.set(doc::ENCODINGS[tag(s) as usize]);
                d.window.setDocumentEdited(true);
                d.refresh_title();
            }
        }

        #[unsafe(method(setEol:))]
        fn set_eol(&self, s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                d.eol.set([files::Eol::Lf, files::Eol::Crlf, files::Eol::Cr][tag(s) as usize]);
                d.window.setDocumentEdited(true);
                d.refresh_title();
            }
        }

        #[unsafe(method(setLang:))]
        fn set_lang(&self, s: Option<&AnyObject>) {
            if let Some(d) = doc::key(self.mtm()) {
                d.lang.set(tag(s) as usize);
                lang::highlight(&d);
                d.refresh_title();
            }
        }

        // ----- Macros -----
        #[unsafe(method(recordMacro:))]
        fn record_macro(&self, _s: Option<&AnyObject>) {
            ops::toggle_recording();
        }

        #[unsafe(method(playMacro:))]
        fn play_macro(&self, _s: Option<&AnyObject>) {
            ops::play_macro(self.mtm(), 1);
        }

        #[unsafe(method(playMacroN:))]
        fn play_macro_n(&self, _s: Option<&AnyObject>) {
            ops::play_macro_n(self.mtm());
        }

        // ----- Herramientas -----
        #[unsafe(method(toolOp:))]
        fn tool_op(&self, s: Option<&AnyObject>) {
            use ops::Tool::*;
            let t = match tag(s) {
                0 => Base64Encode,
                1 => Base64Decode,
                2 => UrlEncode,
                _ => UrlDecode,
            };
            ops::tool(self.mtm(), t);
        }

        #[unsafe(method(hashOp:))]
        fn hash_op(&self, s: Option<&AnyObject>) {
            ops::hash(self.mtm(), tag(s));
        }

        // ----- Internos -----
        #[unsafe(method(highlightPending:))]
        fn highlight_pending(&self, _s: Option<&AnyObject>) {
            for d in doc::all() {
                if d.needs_highlight.get() {
                    lang::highlight(&d);
                }
            }
        }

        #[unsafe(method(clipChanged:))]
        fn clip_changed(&self, _n: &NSNotification) {
            for d in doc::all() {
                d.ruler.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            self.validate_impl(item)
        }
    }
);

impl Delegate {
fn do_command_impl(&self, tv: &NSTextView, cmd: Sel) -> bool {
        ops::record_cmd(cmd);
        let mtm = self.mtm();
        if cmd == sel!(insertNewline:) {
            let text = tv.string().to_string();
            let sel = tv.selectedRange();
            let at = ops::byte_at(&text, sel.location);
            let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let indent: String = text[line_start..at].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            ops::suppress(|| unsafe {
                tv.insertText_replacementRange(&NSString::from_str(&format!("\n{indent}")), sel);
            });
            return true;
        }
        if cmd == sel!(insertTab:) {
            if let Some(c) = ops::ctx(mtm) {
                if c.text[c.a..c.b].contains('\n') {
                    ops::indent(mtm, true);
                    return true;
                }
            }
        }
        if cmd == sel!(insertBacktab:) {
            ops::indent(mtm, false);
            return true;
        }
        false
    }


fn validate_impl(&self, item: &NSMenuItem) -> bool {
        let mtm = self.mtm();
        let d = doc::key(mtm);
        let action = item.action();
        let on = |b: bool| item.setState(if b { 1 } else { 0 });
        if action == Some(sel!(toggleWrap:)) {
            on(d.as_ref().is_some_and(|d| d.wrap.get()));
        } else if action == Some(sel!(toggleLineNumbers:)) {
            on(prefs::line_numbers());
        } else if action == Some(sel!(toggleInvisibles:)) {
            on(prefs::invisibles());
        } else if action == Some(sel!(alwaysOnTop:)) {
            on(d.as_ref().is_some_and(|d| d.window.level() > 0));
        } else if action == Some(sel!(setEncoding:)) {
            on(d.as_ref().is_some_and(|d| doc::ENCODINGS[item.tag() as usize] == d.encoding.get()));
        } else if action == Some(sel!(setEol:)) {
            on(d.as_ref().is_some_and(|d| [files::Eol::Lf, files::Eol::Crlf, files::Eol::Cr][item.tag() as usize] == d.eol.get()));
        } else if action == Some(sel!(setLang:)) {
            on(d.as_ref().is_some_and(|d| d.lang.get() == item.tag() as usize));
        } else if action == Some(sel!(recordMacro:)) {
            item.setTitle(&NSString::from_str(if ops::recording() { "Detener grabación" } else { "Grabar macro" }));
        } else if action == Some(sel!(reloadDoc:)) {
            return d.is_some_and(|d| d.path.borrow().is_some());
        }
        true
    }

    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }

    fn schedule_highlight(&self) {
        unsafe {
            let _: () = msg_send![NSObject::class(), cancelPreviousPerformRequestsWithTarget: self, selector: sel!(highlightPending:), object: Option::<&AnyObject>::None];
            let _: () = msg_send![self, performSelector: sel!(highlightPending:), withObject: Option::<&AnyObject>::None, afterDelay: 0.15f64];
        }
    }
}

fn should_close(mtm: MainThreadMarker, w: &NSWindow) -> bool {
    let Some(d) = doc::by_window(w as *const NSWindow as *const AnyObject) else { return true };
    if doc::all().len() == 1 {
        // Cerrar la última ventana cierra la app: se guarda la sesión, sin preguntar.
        doc::save_session();
        true
    } else {
        // Cerrar una pestaña sí pregunta, como Notepad++.
        doc::confirm_close(mtm, &d)
    }
}

fn completions_impl(tv: &NSTextView, range: NSRange) -> Retained<NSArray<NSString>> {
    let Some(d) = doc::by_view(tv as *const NSTextView as *const AnyObject) else { return NSArray::new() };
    let partial = tv.string().substringWithRange(range).to_string();
    let words: Vec<Retained<NSString>> = ops::completions(&d, &partial).iter().map(|w| NSString::from_str(w)).collect();
    NSArray::from_retained_slice(&words)
}

pub fn save_panel(mtm: MainThreadMarker, name: &str) -> Option<String> {
    let panel = NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    if panel.runModal() == NSModalResponseOK {
        panel.URL()?.path().map(|p| p.to_string())
    } else {
        None
    }
}

fn main() {
    let mtm = MainThreadMarker::new().expect("debe correr en el hilo principal");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = Delegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    menu::install(mtm, &app, &delegate);
    app.run();
}
