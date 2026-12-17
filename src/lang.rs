use crate::doc::Doc;
use objc2::rc::Retained;
use objc2_app_kit::{NSBackgroundColorAttributeName, NSColor, NSForegroundColorAttributeName};
use objc2_foundation::NSRange;
use regex::{Regex, RegexBuilder};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Kind {
    Keyword,
    Type,
    Str,
    Comment,
    Number,
    Attr,
    Tag,
    Pre,
}

fn color(k: Kind) -> Retained<NSColor> {
    match k {
        Kind::Keyword => NSColor::systemPinkColor(),
        Kind::Type => NSColor::systemTealColor(),
        Kind::Str => NSColor::systemRedColor(),
        Kind::Comment => NSColor::systemGrayColor(),
        Kind::Number => NSColor::systemPurpleColor(),
        Kind::Attr => NSColor::systemOrangeColor(),
        Kind::Tag => NSColor::systemBlueColor(),
        Kind::Pre => NSColor::systemBrownColor(),
    }
}

pub struct Lang {
    pub name: &'static str,
    pub exts: &'static [&'static str],
    pub names: &'static [&'static str],
    pub line_comment: Option<&'static str>,
    pub block_comment: Option<(&'static str, &'static str)>,
    pub keywords: Vec<&'static str>,
    regions: Option<Regex>,
    region_kinds: Vec<Kind>,
    rules: Vec<(Regex, Kind)>,
}

// Patrones comunes (sin grupos de captura: las regiones se combinan con grupos).
const DQ: &str = r#""(?:[^"\\\n]|\\.)*""#;
const SQ: &str = r"'(?:[^'\\\n]|\\.)*'";
const CHR: &str = r"'(?:[^'\\\n]|\\.)'";
const BT: &str = r"`(?:[^`\\]|\\.)*`";
const TDQ: &str = r#""""[\s\S]*?""""#;
const TSQ: &str = r"'''[\s\S]*?'''";
const SLASH: &str = r"//.*";
const HASH: &str = r"#.*";
const CBLOCK: &str = r"/\*[\s\S]*?\*/";
const NUM: &str = r"\b(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?)\b";
const CAP: &str = r"\b[A-Z][A-Za-z0-9_]*\b";
const ANNOT: &str = r"@\w+";
const CPRE: &str = r"(?m)^\s*#\s*\w+";

struct Spec {
    name: &'static str,
    exts: &'static [&'static str],
    names: &'static [&'static str],
    line: Option<&'static str>,
    block: Option<(&'static str, &'static str)>,
    keywords: &'static str,
    types: &'static str,
    ci: bool,
    regions: &'static [(&'static str, Kind)],
    rules: &'static [(&'static str, Kind)],
    numbers: bool,
    cap_types: bool,
}

const BASE: Spec = Spec {
    name: "",
    exts: &[],
    names: &[],
    line: None,
    block: None,
    keywords: "",
    types: "",
    ci: false,
    regions: &[],
    rules: &[],
    numbers: true,
    cap_types: false,
};

fn words(list: &str) -> String {
    let alts: Vec<String> = list.split_whitespace().map(regex::escape).collect();
    format!(r"\b(?:{})\b", alts.join("|"))
}

fn build(s: Spec) -> Lang {
    let re = |p: &str| RegexBuilder::new(p).case_insensitive(s.ci).multi_line(true).build().expect(p);
    let regions = (!s.regions.is_empty()).then(|| {
        let p: Vec<String> = s.regions.iter().map(|(p, _)| format!("({p})")).collect();
        re(&p.join("|"))
    });
    let mut rules = Vec::new();
    if s.numbers {
        rules.push((re(NUM), Kind::Number));
    }
    if s.cap_types {
        rules.push((re(CAP), Kind::Type));
    }
    if !s.types.is_empty() {
        rules.push((re(&words(s.types)), Kind::Type));
    }
    if !s.keywords.is_empty() {
        rules.push((re(&words(s.keywords)), Kind::Keyword));
    }
    for (p, k) in s.rules {
        rules.push((re(p), *k));
    }
    Lang {
        name: s.name,
        exts: s.exts,
        names: s.names,
        line_comment: s.line,
        block_comment: s.block,
        keywords: s.keywords.split_whitespace().collect(),
        regions,
        region_kinds: s.regions.iter().map(|(_, k)| *k).collect(),
        rules,
    }
}

use Kind::*;

pub fn all() -> &'static [Lang] {
    static LANGS: OnceLock<Vec<Lang>> = OnceLock::new();
    LANGS.get_or_init(|| {
        vec![
            build(Spec { name: "Texto plano", exts: &["txt", "log", "text"], numbers: false, ..BASE }),
            build(Spec {
                name: "Batch", exts: &["bat", "cmd"], line: Some("REM"), ci: true,
                keywords: "echo set if else goto call exit for in do not exist defined errorlevel setlocal endlocal pause cls shift start off on equ neq lss leq gtr geq",
                regions: &[(r"(?m)^\s*(?:rem\b|::).*", Comment), (DQ, Str)],
                rules: &[(r"%[\w~]+%?|!\w+!", Type), (r"(?m)^:\w+", Tag)], ..BASE }),
            build(Spec {
                name: "C / C++ / Objective-C", exts: &["c", "h", "cpp", "cc", "cxx", "hpp", "hh", "hxx", "m", "mm", "ino"],
                line: Some("//"), block: Some(("/*", "*/")),
                keywords: "auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while bool true false nullptr class namespace template typename public private protected virtual override final new delete this throw try catch using operator friend explicit constexpr noexcept static_cast dynamic_cast reinterpret_cast const_cast mutable decltype nil YES NO self super id",
                types: "size_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t std string vector map NSString NSObject NSInteger CGFloat",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (DQ, Str), (CHR, Str)],
                rules: &[(CPRE, Pre)], ..BASE }),
            build(Spec {
                name: "C#", exts: &["cs", "csx"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while var async await get set value yield record init required partial where dynamic",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (r#"@"(?:[^"]|"")*""#, Str), (DQ, Str), (CHR, Str)],
                rules: &[(CPRE, Pre)], cap_types: true, ..BASE }),
            build(Spec {
                name: "CSS / SCSS / Less", exts: &["css", "scss", "sass", "less"], block: Some(("/*", "*/")),
                regions: &[(CBLOCK, Comment), (DQ, Str), (SQ, Str)],
                rules: &[
                    (r"[.#][A-Za-z_][\w-]*", Tag),
                    (r"(?m)^\s+[\w-]+\s*:", Attr),
                    (r"-?\b\d+(?:\.\d+)?(?:px|em|rem|%|vh|vw|s|ms|deg|fr|pt|ch)?", Number),
                    (r"#[0-9a-fA-F]{3,8}\b", Number),
                    (r"@[\w-]+|!important", Keyword),
                    (r"\$[\w-]+", Type),
                ],
                numbers: false, ..BASE }),
            build(Spec {
                name: "Dockerfile", exts: &["dockerfile"], names: &["dockerfile", "containerfile"], line: Some("#"), ci: true,
                keywords: "FROM RUN CMD LABEL EXPOSE ENV ADD COPY ENTRYPOINT VOLUME USER WORKDIR ARG ONBUILD STOPSIGNAL HEALTHCHECK SHELL AS",
                regions: &[(HASH, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"\$\{?\w+\}?", Type)], ..BASE }),
            build(Spec {
                name: "Go", exts: &["go"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var true false nil iota",
                types: "bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr any make new len cap append copy delete panic recover",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (BT, Str), (DQ, Str), (CHR, Str)], ..BASE }),
            build(Spec {
                name: "HTML / XML", exts: &["html", "htm", "xhtml", "xml", "svg", "plist", "xsd", "xsl", "vue", "csproj"],
                block: Some(("<!--", "-->")),
                regions: &[(r"<!--[\s\S]*?-->", Comment), (r"<!\[CDATA\[[\s\S]*?\]\]>", Str)],
                rules: &[
                    (r"\b[\w:-]+\s*=", Attr),
                    (r#"=\s*(?:"[^"]*"|'[^']*')"#, Str),
                    (r"&#?\w+;", Number),
                    (r"</?[A-Za-z][\w:.-]*|/?>|<\?[\w-]*|\?>|<!DOCTYPE\b", Tag),
                ],
                numbers: false, ..BASE }),
            build(Spec {
                name: "INI / TOML / .env", exts: &["ini", "cfg", "conf", "toml", "properties", "env", "editorconfig"],
                names: &[".env", ".editorconfig", ".gitconfig"], line: Some("#"),
                keywords: "true false",
                regions: &[(r"(?m)^\s*[;#].*", Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"(?m)^\s*\[[^\]\n]*\]", Keyword), (r"(?m)^\s*[\w.\-]+\s*=", Attr)], ..BASE }),
            build(Spec {
                name: "Java", exts: &["java"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while true false null var record yield sealed permits",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (TDQ, Str), (DQ, Str), (CHR, Str)],
                rules: &[(ANNOT, Pre)], cap_types: true, ..BASE }),
            build(Spec {
                name: "JavaScript / TypeScript", exts: &["js", "mjs", "cjs", "jsx", "ts", "tsx", "mts", "cts"],
                line: Some("//"), block: Some(("/*", "*/")),
                keywords: "break case catch class const continue debugger default delete do else export extends finally for function if import in instanceof let new return super switch this throw try typeof var void while with yield async await of static get set from as true false null undefined interface type enum implements private public protected readonly abstract declare namespace keyof satisfies",
                types: "Array Object String Number Boolean Promise Map Set Date RegExp Error JSON Math Symbol console window document any number string boolean never unknown",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (BT, Str), (DQ, Str), (SQ, Str)],
                rules: &[(ANNOT, Pre)], ..BASE }),
            build(Spec {
                name: "JSON", exts: &["json", "jsonc", "json5", "geojson"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "true false null",
                regions: &[(r#""(?:[^"\\\n]|\\.)*"\s*:"#, Attr), (DQ, Str), (SLASH, Comment), (CBLOCK, Comment)], ..BASE }),
            build(Spec {
                name: "Kotlin", exts: &["kt", "kts"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while by catch constructor companion const data enum finally get import init inline inner internal lateinit open operator out override private protected public reified sealed set suspend tailrec vararg where abstract annotation",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (TDQ, Str), (DQ, Str), (CHR, Str)],
                rules: &[(ANNOT, Pre)], cap_types: true, ..BASE }),
            build(Spec {
                name: "Lua", exts: &["lua"], line: Some("--"),
                keywords: "and break do else elseif end false for function goto if in local nil not or repeat return then true until while",
                regions: &[(r"--\[\[[\s\S]*?\]\]", Comment), (r"--.*", Comment), (r"\[\[[\s\S]*?\]\]", Str), (DQ, Str), (SQ, Str)], ..BASE }),
            build(Spec {
                name: "Makefile", exts: &["mk", "mak"], names: &["makefile", "gnumakefile"], line: Some("#"),
                keywords: "ifeq ifneq ifdef ifndef else endif include define endef export override",
                regions: &[(HASH, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"(?m)^[\w.\-/ %]+:", Tag), (r"\$\(\w+\)|\$\{\w+\}|\$[@<^*?]", Type)],
                numbers: false, ..BASE }),
            build(Spec {
                name: "Markdown", exts: &["md", "markdown", "mdown", "mkd"], block: Some(("<!--", "-->")),
                regions: &[(r"(?m)^```[\s\S]*?^```", Str), (r"`[^`\n]+`", Str), (r"<!--[\s\S]*?-->", Comment)],
                rules: &[
                    (r"(?m)^\s*(?:[-*+]|\d+\.)\s", Number),
                    (r"\*\*[^*\n]+\*\*|__[^_\n]+__", Type),
                    (r"!?\[[^\]\n]*\]\([^)\n]*\)", Tag),
                    (r"(?m)^>.*$", Comment),
                    (r"(?m)^#{1,6}\s.*$", Keyword),
                ],
                numbers: false, ..BASE }),
            build(Spec {
                name: "PHP", exts: &["php", "phtml"], line: Some("//"), block: Some(("/*", "*/")), ci: true,
                keywords: "abstract and array as break callable case catch class clone const continue declare default do echo else elseif empty enddeclare endfor endforeach endif endswitch endwhile extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset list match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield true false null self parent",
                regions: &[(SLASH, Comment), (r"#[^\[].*", Comment), (CBLOCK, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"\$\w+", Type), (r"<\?php|<\?=|\?>", Pre)], ..BASE }),
            build(Spec {
                name: "PowerShell", exts: &["ps1", "psm1", "psd1"], line: Some("#"), block: Some(("<#", "#>")), ci: true,
                keywords: "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach function if in param process return switch throw trap try until using var while",
                regions: &[(r"<#[\s\S]*?#>", Comment), (HASH, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"\$[\w:]+", Type), (r"\b[A-Z][a-z]+-[A-Z]\w+", Tag)], ..BASE }),
            build(Spec {
                name: "Python", exts: &["py", "pyw", "pyi"], line: Some("#"),
                keywords: "False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield match case self cls",
                types: "int float str bool list dict set frozenset tuple bytes object type len print range enumerate zip map filter sorted isinstance super open Exception ValueError TypeError KeyError IndexError",
                regions: &[(TDQ, Str), (TSQ, Str), (HASH, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"(?m)^\s*@[\w.]+", Pre)], ..BASE }),
            build(Spec {
                name: "Ruby", exts: &["rb", "rake", "gemspec", "ru"], names: &["gemfile", "rakefile", "podfile"], line: Some("#"),
                keywords: "BEGIN END alias and begin break case class def do else elsif end ensure false for if in module next nil not or redo rescue retry return self super then true undef unless until when while yield require require_relative attr_accessor attr_reader attr_writer puts private protected public lambda proc",
                regions: &[(r"(?m)^=begin[\s\S]*?^=end", Comment), (HASH, Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"\s:\w+", Type), (r"@{1,2}\w+", Attr)], cap_types: true, ..BASE }),
            build(Spec {
                name: "Rust", exts: &["rs"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while macro_rules",
                types: "i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (DQ, Str), (CHR, Str)],
                rules: &[(r"\b\w+!", Pre), (r"#!?\[[^\]\n]*\]", Pre), (r"'\w+\b", Attr)], cap_types: true, ..BASE }),
            build(Spec {
                name: "Shell (bash / zsh)", exts: &["sh", "bash", "zsh", "ksh", "fish", "command"],
                names: &[".bashrc", ".zshrc", ".profile", ".bash_profile", ".zprofile", ".zshenv"], line: Some("#"),
                keywords: "if then else elif fi case esac for select while until do done in function time return exit break continue local export readonly declare unset shift source alias echo printf read cd test eval exec set trap true false",
                regions: &[(r"(?m)(?:^|\s)#.*", Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"\$\{[^}\n]*\}|\$\w+|\$[@#?$!*0-9-]", Type)], ..BASE }),
            build(Spec {
                name: "SQL", exts: &["sql", "ddl", "dml"], line: Some("--"), block: Some(("/*", "*/")), ci: true,
                keywords: "select from where and or not insert into values update set delete create table drop alter add column index view as join inner left right outer full cross on group by order having limit offset union all distinct case when then else end is null like ilike in between exists primary key foreign references default unique check constraint database schema if begin commit rollback transaction grant revoke with returning asc desc cascade trigger procedure function return declare true false",
                types: "int integer bigint smallint tinyint decimal numeric float real double varchar char text date time timestamp datetime boolean bool blob json jsonb uuid serial count sum avg min max coalesce",
                regions: &[(r"--.*", Comment), (CBLOCK, Comment), (SQ, Str), (DQ, Attr), (BT, Attr)], ..BASE }),
            build(Spec {
                name: "Swift", exts: &["swift"], line: Some("//"), block: Some(("/*", "*/")),
                keywords: "associatedtype class deinit enum extension fileprivate func import init inout internal let open operator private precedencegroup protocol public rethrows static struct subscript typealias var break case catch continue default defer do else fallthrough for guard if in repeat return throw throws switch where while as await async false is nil self Self super true try actor some any final lazy mutating nonmutating override required weak unowned convenience dynamic indirect optional get set willSet didSet",
                regions: &[(SLASH, Comment), (CBLOCK, Comment), (TDQ, Str), (DQ, Str)],
                rules: &[(ANNOT, Pre), (r"#\w+", Pre)], cap_types: true, ..BASE }),
            build(Spec {
                name: "YAML", exts: &["yml", "yaml"], line: Some("#"),
                keywords: "true false null yes no on off",
                regions: &[(r"(?m)(?:^|\s)#.*", Comment), (DQ, Str), (SQ, Str)],
                rules: &[(r"(?m)^\s*-?\s*[\w.\-/]+\s*:(?:\s|$)", Attr), (r"[&*][\w-]+", Pre), (r"(?m)^(?:---|\.\.\.)\s*$", Keyword)], ..BASE }),
        ]
    })
}

pub fn detect(path: Option<&Path>, text: &str) -> usize {
    let langs = all();
    if let Some(p) = path {
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some(i) = langs.iter().position(|l| l.names.contains(&name.as_str())) {
            return i;
        }
        if !ext.is_empty() {
            if let Some(i) = langs.iter().position(|l| l.exts.contains(&ext.as_str())) {
                return i;
            }
        }
    }
    if let Some(first) = text.strip_prefix("#!").and_then(|t| t.lines().next()) {
        for (needle, name) in [("python", "Python"), ("node", "JavaScript / TypeScript"), ("ruby", "Ruby"), ("php", "PHP"), ("pwsh", "PowerShell"), ("sh", "Shell (bash / zsh)")] {
            if first.contains(needle) {
                return langs.iter().position(|l| l.name == name).unwrap_or(0);
            }
        }
    }
    0
}

/// Tabla byte -> offset UTF-16 (NSRange usa UTF-16).
pub fn utf16_map(text: &str) -> Vec<u32> {
    let mut map = vec![0u32; text.len() + 1];
    let mut u = 0u32;
    for (i, c) in text.char_indices() {
        for b in 0..c.len_utf8() {
            map[i + b] = u;
        }
        u += c.len_utf16() as u32;
    }
    map[text.len()] = u;
    map
}

const MAX_HIGHLIGHT: usize = 3_000_000;

/// Colorea con atributos temporales del layout manager: no toca el texto ni el deshacer.
pub fn highlight(d: &Doc) {
    d.needs_highlight.set(false);
    let Some(lm) = (unsafe { d.view.layoutManager() }) else { return };
    let text = d.text();
    let map = utf16_map(&text);
    let full = NSRange::new(0, map[text.len()] as usize);
    unsafe { lm.removeTemporaryAttribute_forCharacterRange(NSForegroundColorAttributeName, full) };
    let lang = &all()[d.lang.get()];
    if d.lang.get() == 0 || text.len() > MAX_HIGHLIGHT {
        return;
    }
    let range = |a: usize, b: usize| NSRange::new(map[a] as usize, (map[b] - map[a]) as usize);
    let colors: Vec<Retained<NSColor>> = [Keyword, Type, Str, Comment, Number, Attr, Tag, Pre].into_iter().map(color).collect();
    let col = |k: Kind| &colors[k as usize];

    let mut protected: Vec<(usize, usize)> = Vec::new();
    if let Some(re) = &lang.regions {
        for caps in re.captures_iter(&text) {
            let m = caps.get(0).unwrap();
            if m.is_empty() {
                continue;
            }
            if let Some(g) = (1..caps.len()).find(|&g| caps.get(g).is_some()) {
                unsafe { lm.addTemporaryAttribute_value_forCharacterRange(NSForegroundColorAttributeName, col(lang.region_kinds[g - 1]), range(m.start(), m.end())) };
            }
            protected.push((m.start(), m.end()));
        }
    }
    for (re, kind) in &lang.rules {
        for m in re.find_iter(&text) {
            if m.is_empty() {
                continue;
            }
            let i = protected.partition_point(|p| p.1 <= m.start());
            if i < protected.len() && protected[i].0 < m.end() {
                continue;
            }
            unsafe { lm.addTemporaryAttribute_value_forCharacterRange(NSForegroundColorAttributeName, col(*kind), range(m.start(), m.end())) };
        }
    }
}

/// Resalta todas las apariciones de la palabra seleccionada. Devuelve el número de coincidencias.
pub fn smart_highlight(d: &Doc) -> usize {
    let Some(lm) = (unsafe { d.view.layoutManager() }) else { return 0 };
    let ns = d.view.string();
    let full = NSRange::new(0, ns.length());
    unsafe { lm.removeTemporaryAttribute_forCharacterRange(NSBackgroundColorAttributeName, full) };
    let sel = d.view.selectedRange();
    if sel.length == 0 || sel.length > 200 || full.length > MAX_HIGHLIGHT {
        return 0;
    }
    let word = ns.substringWithRange(sel).to_string();
    if !word.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return 0;
    }
    let Ok(re) = Regex::new(&format!(r"\b{}\b", regex::escape(&word))) else { return 0 };
    let text = ns.to_string();
    let map = utf16_map(&text);
    let bg = NSColor::systemYellowColor().colorWithAlphaComponent(0.35);
    let mut count = 0;
    for m in re.find_iter(&text).take(10_000) {
        let r = NSRange::new(map[m.start()] as usize, (map[m.end()] - map[m.start()]) as usize);
        if r != sel {
            unsafe { lm.addTemporaryAttribute_value_forCharacterRange(NSBackgroundColorAttributeName, &bg, r) };
        }
        count += 1;
    }
    count
}
