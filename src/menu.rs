use crate::lang;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

const UP: char = '\u{F700}';
const DOWN: char = '\u{F701}';
const F3: char = '\u{F706}';

struct B<'a> {
    mtm: MainThreadMarker,
    target: &'a AnyObject,
}

impl B<'_> {
    /// `mods`: "" = ⌘, letras extra: s = ⇧, o = ⌥, c = ⌃, n = sin ⌘.
    fn add(&self, menu: &NSMenu, title: &str, action: Sel, key: &str, mods: &str, mine: bool, tag: isize) {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                self.mtm.alloc(),
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            )
        };
        let mut m = if mods.contains('n') { NSEventModifierFlags::empty() } else { NSEventModifierFlags::Command };
        if mods.contains('s') {
            m |= NSEventModifierFlags::Shift;
        }
        if mods.contains('o') {
            m |= NSEventModifierFlags::Option;
        }
        if mods.contains('c') {
            m |= NSEventModifierFlags::Control;
        }
        item.setKeyEquivalentModifierMask(m);
        item.setTag(tag);
        if mine {
            unsafe { item.setTarget(Some(self.target)) };
        }
        menu.addItem(&item);
    }

    /// Acción propia de Bloc (target = delegate).
    fn my(&self, menu: &NSMenu, title: &str, action: Sel, key: &str, mods: &str, tag: isize) {
        self.add(menu, title, action, key, mods, true, tag);
    }

    /// Acción estándar de AppKit (va por la cadena de respondedores).
    fn sys(&self, menu: &NSMenu, title: &str, action: Sel, key: &str, mods: &str, tag: isize) {
        self.add(menu, title, action, key, mods, false, tag);
    }

    fn sep(&self, menu: &NSMenu) {
        menu.addItem(&NSMenuItem::separatorItem(self.mtm));
    }

    fn sub(&self, parent: &NSMenu, title: &str) -> Retained<NSMenu> {
        let m = NSMenu::initWithTitle(self.mtm.alloc(), &NSString::from_str(title));
        let item = NSMenuItem::new(self.mtm);
        item.setTitle(&NSString::from_str(title));
        item.setSubmenu(Some(&m));
        parent.addItem(&item);
        m
    }
}

fn key(c: char) -> String {
    c.to_string()
}

pub fn install(mtm: MainThreadMarker, app: &NSApplication, delegate: &AnyObject) {
    let b = B { mtm, target: delegate };
    let bar = NSMenu::new(mtm);

    let m = b.sub(&bar, "Bloc");
    b.sys(&m, "Acerca de Bloc", sel!(orderFrontStandardAboutPanel:), "", "", 0);
    b.sep(&m);
    b.sys(&m, "Ocultar Bloc", sel!(hide:), "h", "", 0);
    b.sys(&m, "Ocultar otras", sel!(hideOtherApplications:), "h", "o", 0);
    b.sep(&m);
    b.sys(&m, "Salir de Bloc", sel!(terminate:), "q", "", 0);

    let m = b.sub(&bar, "Archivo");
    b.my(&m, "Nuevo", sel!(newDoc:), "n", "", 0);
    b.my(&m, "Abrir…", sel!(openDoc:), "o", "", 0);
    b.my(&m, "Recargar desde el disco", sel!(reloadDoc:), "", "", 0);
    b.sep(&m);
    b.my(&m, "Guardar", sel!(saveDoc:), "s", "", 0);
    b.my(&m, "Guardar como…", sel!(saveDocAs:), "s", "s", 0);
    b.my(&m, "Guardar todo", sel!(saveAll:), "s", "o", 0);
    b.sep(&m);
    b.sys(&m, "Cerrar pestaña", sel!(performClose:), "w", "", 0);
    b.sep(&m);
    b.sys(&m, "Imprimir…", sel!(print:), "p", "", 0);

    let m = b.sub(&bar, "Edición");
    b.sys(&m, "Deshacer", sel!(undo:), "z", "", 0);
    b.sys(&m, "Rehacer", sel!(redo:), "z", "s", 0);
    b.sep(&m);
    b.sys(&m, "Cortar", sel!(cut:), "x", "", 0);
    b.sys(&m, "Copiar", sel!(copy:), "c", "", 0);
    b.sys(&m, "Pegar", sel!(paste:), "v", "", 0);
    b.sys(&m, "Seleccionar todo", sel!(selectAll:), "a", "", 0);
    b.sep(&m);
    b.my(&m, "Duplicar línea / selección", sel!(lineOp:), "d", "", 0);
    b.my(&m, "Eliminar línea", sel!(lineOp:), "k", "s", 1);
    b.my(&m, "Mover línea arriba", sel!(lineOp:), &key(UP), "o", 2);
    b.my(&m, "Mover línea abajo", sel!(lineOp:), &key(DOWN), "o", 3);
    b.my(&m, "Unir líneas", sel!(lineOp:), "j", "", 4);
    b.sep(&m);
    b.my(&m, "Comentar / descomentar", sel!(toggleComment:), "/", "", 0);
    b.my(&m, "Aumentar sangría", sel!(indentMore:), "]", "", 0);
    b.my(&m, "Reducir sangría", sel!(indentLess:), "[", "", 0);
    b.sys(&m, "Autocompletar", sel!(complete:), "\u{1b}", "no", 0);
    b.my(&m, "Insertar fecha y hora", sel!(insertDate:), "", "", 0);

    let lines = b.sub(&m, "Operaciones de línea");
    b.my(&lines, "Ordenar A → Z", sel!(lineOp:), "", "", 10);
    b.my(&lines, "Ordenar Z → A", sel!(lineOp:), "", "", 11);
    b.my(&lines, "Ordenar sin distinguir mayúsculas", sel!(lineOp:), "", "", 12);
    b.my(&lines, "Ordenar numéricamente", sel!(lineOp:), "", "", 13);
    b.my(&lines, "Invertir orden", sel!(lineOp:), "", "", 14);
    b.sep(&lines);
    b.my(&lines, "Eliminar líneas duplicadas", sel!(lineOp:), "", "", 15);
    b.my(&lines, "Eliminar líneas vacías", sel!(lineOp:), "", "", 16);
    b.sep(&lines);
    b.my(&lines, "Quitar espacios finales", sel!(lineOp:), "", "", 17);
    b.my(&lines, "Quitar espacios iniciales", sel!(lineOp:), "", "", 18);
    b.my(&lines, "Tabulaciones a espacios", sel!(lineOp:), "", "", 19);
    b.my(&lines, "Espacios iniciales a tabulaciones", sel!(lineOp:), "", "", 20);

    let case = b.sub(&m, "Convertir mayúsculas/minúsculas");
    b.my(&case, "MAYÚSCULAS", sel!(caseOp:), "u", "s", 0);
    b.my(&case, "minúsculas", sel!(caseOp:), "u", "", 1);
    b.my(&case, "Tipo Título", sel!(caseOp:), "", "", 2);
    b.my(&case, "Tipo oración", sel!(caseOp:), "", "", 3);
    b.my(&case, "iNVERTIR", sel!(caseOp:), "", "", 4);

    let m = b.sub(&bar, "Buscar");
    let finder = sel!(performTextFinderAction:);
    b.sys(&m, "Buscar (barra)…", finder, "f", "", 1);
    b.sys(&m, "Buscar siguiente", finder, "g", "", 2);
    b.sys(&m, "Buscar anterior", finder, "g", "s", 3);
    b.sys(&m, "Usar selección para buscar", finder, "e", "", 7);
    b.sep(&m);
    b.my(&m, "Buscar y reemplazar (regex)…", sel!(showFind:), "f", "o", 0);
    b.my(&m, "Siguiente coincidencia", sel!(findNext:), &key(F3), "n", 0);
    b.my(&m, "Coincidencia anterior", sel!(findPrev:), &key(F3), "ns", 0);
    b.my(&m, "Buscar en archivos…", sel!(findInFiles:), "f", "s", 0);
    b.sep(&m);
    b.my(&m, "Ir a la línea…", sel!(goToLine:), "l", "", 0);

    let m = b.sub(&bar, "Ver");
    b.my(&m, "Ajuste de línea", sel!(toggleWrap:), "z", "o", 0);
    b.my(&m, "Números de línea", sel!(toggleLineNumbers:), "", "", 0);
    b.my(&m, "Mostrar espacios y saltos", sel!(toggleInvisibles:), "i", "o", 0);
    b.sep(&m);
    b.my(&m, "Aumentar zoom", sel!(zoom:), "=", "", 1);
    b.my(&m, "Reducir zoom", sel!(zoom:), "-", "", -1);
    b.my(&m, "Zoom normal", sel!(zoom:), "0", "", 0);
    b.sep(&m);
    b.my(&m, "Siempre encima", sel!(alwaysOnTop:), "", "", 0);
    b.sys(&m, "Pantalla completa", sel!(toggleFullScreen:), "f", "c", 0);

    let m = b.sub(&bar, "Codificación");
    for (i, e) in crate::doc::ENCODINGS.iter().enumerate() {
        b.my(&m, e.name(), sel!(setEncoding:), "", "", i as isize);
    }
    b.sep(&m);
    for (i, t) in ["Unix / macOS (LF)", "Windows (CRLF)", "Mac clásico (CR)"].iter().enumerate() {
        b.my(&m, t, sel!(setEol:), "", "", i as isize);
    }

    let m = b.sub(&bar, "Lenguaje");
    for (i, l) in lang::all().iter().enumerate() {
        b.my(&m, l.name, sel!(setLang:), "", "", i as isize);
    }

    let m = b.sub(&bar, "Macro");
    b.my(&m, "Grabar macro", sel!(recordMacro:), "r", "cs", 0);
    b.my(&m, "Reproducir macro", sel!(playMacro:), "p", "cs", 0);
    b.my(&m, "Reproducir varias veces…", sel!(playMacroN:), "", "", 0);

    let m = b.sub(&bar, "Herramientas");
    b.my(&m, "Base64: codificar", sel!(toolOp:), "", "", 0);
    b.my(&m, "Base64: decodificar", sel!(toolOp:), "", "", 1);
    b.my(&m, "URL: codificar", sel!(toolOp:), "", "", 2);
    b.my(&m, "URL: decodificar", sel!(toolOp:), "", "", 3);
    b.sep(&m);
    b.my(&m, "MD5", sel!(hashOp:), "", "", 0);
    b.my(&m, "SHA-1", sel!(hashOp:), "", "", 1);
    b.my(&m, "SHA-256", sel!(hashOp:), "", "", 2);
    b.my(&m, "SHA-512", sel!(hashOp:), "", "", 3);

    let m = b.sub(&bar, "Ventana");
    b.sys(&m, "Minimizar", sel!(performMiniaturize:), "m", "", 0);
    b.sys(&m, "Mostrar barra de pestañas", sel!(toggleTabBar:), "", "", 0);
    b.sys(&m, "Pestaña siguiente", sel!(selectNextTab:), "]", "s", 0);
    b.sys(&m, "Pestaña anterior", sel!(selectPreviousTab:), "[", "s", 0);
    b.sys(&m, "Mover pestaña a ventana nueva", sel!(moveTabToNewWindow:), "", "", 0);
    b.sys(&m, "Unir todas las ventanas", sel!(mergeAllWindows:), "", "", 0);
    app.setWindowsMenu(Some(&m));

    app.setMainMenu(Some(&bar));
}
