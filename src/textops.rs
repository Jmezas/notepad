//! Operaciones de texto puras: trabajan sobre el texto y la selección (offsets en bytes)
//! y devuelven el cambio a aplicar. No dependen de la interfaz.

use base64::Engine;

/// Reemplazar `text[start..end]` por `text` y dejar seleccionado `sel` (bytes del texto nuevo).
pub struct Change {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub sel: (usize, usize),
}

impl Change {
    fn new(start: usize, end: usize, text: String, sel: (usize, usize)) -> Self {
        Change { start, end, text, sel }
    }
}

/// Bloque de líneas que cubre la selección, sin el salto final.
pub fn line_block(t: &str, a: usize, b: usize, whole_if_empty: bool) -> (usize, usize) {
    if whole_if_empty && a == b {
        return (0, t.len());
    }
    let mut e = b;
    if e > a && t.as_bytes()[e - 1] == b'\n' {
        e -= 1;
    }
    let start = t[..a].rfind('\n').map_or(0, |i| i + 1);
    let end = t[e..].find('\n').map_or(t.len(), |i| e + i);
    (start, end)
}

fn map_lines(t: &str, a: usize, b: usize, whole: bool, f: impl FnOnce(Vec<&str>) -> Vec<String>) -> Option<Change> {
    let (s, e) = line_block(t, a, b, whole);
    let out = f(t[s..e].split('\n').collect()).join("\n");
    (out != t[s..e]).then(|| {
        let len = out.len();
        Change::new(s, e, out, (s, s + len))
    })
}

fn map_selection(t: &str, a: usize, b: usize, f: impl FnOnce(&str) -> Option<String>) -> Option<Change> {
    if a == b {
        return None;
    }
    let out = f(&t[a..b])?;
    let len = out.len();
    Some(Change::new(a, b, out, (a, a + len)))
}

// ---------- Líneas ----------

pub fn duplicate(t: &str, a: usize, b: usize) -> Option<Change> {
    if a != b {
        let s = t[a..b].to_string();
        let len = s.len();
        return Some(Change::new(b, b, s, (b, b + len)));
    }
    let (s, e) = line_block(t, a, b, false);
    let line = format!("\n{}", &t[s..e]);
    let caret = a + line.len();
    Some(Change::new(e, e, line, (caret, caret)))
}

pub fn delete_lines(t: &str, a: usize, b: usize) -> Option<Change> {
    let (mut s, mut e) = line_block(t, a, b, false);
    if e < t.len() {
        e += 1;
    } else if s > 0 {
        s -= 1;
    }
    Some(Change::new(s, e, String::new(), (s, s)))
}

pub fn move_lines(t: &str, a: usize, b: usize, up: bool) -> Option<Change> {
    let (s, e) = line_block(t, a, b, false);
    let cur = &t[s..e];
    if up {
        if s == 0 {
            return None;
        }
        let ps = t[..s - 1].rfind('\n').map_or(0, |i| i + 1);
        let prev = &t[ps..s - 1];
        let shift = s - ps;
        Some(Change::new(ps, e, format!("{cur}\n{prev}"), (a - shift, b - shift)))
    } else {
        if e >= t.len() {
            return None;
        }
        let ne = t[e + 1..].find('\n').map_or(t.len(), |i| e + 1 + i);
        let next = &t[e + 1..ne];
        let shift = next.len() + 1;
        Some(Change::new(s, ne, format!("{next}\n{cur}"), (a + shift, b + shift)))
    }
}

pub fn join_lines(t: &str, a: usize, b: usize) -> Option<Change> {
    let (s, mut e) = line_block(t, a, b, false);
    if !t[s..e].contains('\n') {
        if e >= t.len() {
            return None;
        }
        e = t[e + 1..].find('\n').map_or(t.len(), |i| e + 1 + i);
    }
    let mut parts = t[s..e].split('\n');
    let mut out = parts.next().unwrap_or("").trim_end().to_string();
    for p in parts {
        let p = p.trim();
        if !p.is_empty() {
            out.push(' ');
            out.push_str(p);
        }
    }
    let end = s + out.len();
    Some(Change::new(s, e, out, (end, end)))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineOp {
    SortAsc,
    SortDesc,
    SortCaseInsensitive,
    SortNumeric,
    Reverse,
    Unique,
    RemoveEmpty,
    TrimTrailing,
    TrimLeading,
    TabsToSpaces,
    SpacesToTabs,
}

pub fn lines_op(t: &str, a: usize, b: usize, op: LineOp) -> Option<Change> {
    map_lines(t, a, b, true, |mut l| {
        match op {
            LineOp::SortAsc => l.sort(),
            LineOp::SortDesc => l.sort_by(|x, y| y.cmp(x)),
            LineOp::SortCaseInsensitive => l.sort_by_key(|s| s.to_lowercase()),
            LineOp::SortNumeric => l.sort_by(|x, y| {
                let n = |s: &str| {
                    s.trim()
                        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                        .next()
                        .and_then(|v| v.parse::<f64>().ok())
                };
                n(x).partial_cmp(&n(y)).unwrap_or(std::cmp::Ordering::Equal)
            }),
            LineOp::Reverse => l.reverse(),
            LineOp::Unique => {
                let mut seen = std::collections::HashSet::new();
                l.retain(|s| seen.insert(*s));
            }
            LineOp::RemoveEmpty => l.retain(|s| !s.trim().is_empty()),
            LineOp::TrimTrailing => return l.iter().map(|s| s.trim_end().to_string()).collect(),
            LineOp::TrimLeading => return l.iter().map(|s| s.trim_start().to_string()).collect(),
            LineOp::TabsToSpaces => return l.iter().map(|s| s.replace('\t', "    ")).collect(),
            LineOp::SpacesToTabs => {
                return l
                    .iter()
                    .map(|s| {
                        let n = s.len() - s.trim_start_matches(' ').len();
                        format!("{}{}{}", "\t".repeat(n / 4), " ".repeat(n % 4), &s[n..])
                    })
                    .collect();
            }
        }
        l.into_iter().map(String::from).collect()
    })
}

pub fn indent(t: &str, a: usize, b: usize, more: bool) -> Option<Change> {
    map_lines(t, a, b, false, |l| {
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
    })
}

/// Marcadores de comentario según la extensión: (línea, bloque).
pub fn comment_markers(ext: &str) -> (Option<&'static str>, Option<(&'static str, &'static str)>) {
    match ext {
        "rs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "m" | "mm" | "cs" | "java" | "js" | "mjs" | "cjs" | "jsx"
        | "ts" | "tsx" | "go" | "swift" | "kt" | "kts" | "php" | "scala" | "dart" | "json" | "jsonc" => {
            (Some("//"), Some(("/*", "*/")))
        }
        "py" | "sh" | "bash" | "zsh" | "rb" | "yml" | "yaml" | "toml" | "pl" | "r" | "ps1" | "dockerfile" | "mk"
        | "conf" | "ini" | "env" => (Some("#"), None),
        "sql" | "lua" | "hs" => (Some("--"), None),
        "bat" | "cmd" => (Some("REM"), None),
        "html" | "htm" | "xml" | "svg" | "md" | "markdown" | "vue" | "plist" => (None, Some(("<!--", "-->"))),
        "css" | "scss" | "less" => (None, Some(("/*", "*/"))),
        _ => (None, None),
    }
}

pub fn toggle_comment(t: &str, a: usize, b: usize, ext: &str) -> Option<Change> {
    let (line, block) = comment_markers(ext);
    if let Some(p) = line {
        return map_lines(t, a, b, false, |lines| {
            let non_empty: Vec<&&str> = lines.iter().filter(|s| !s.trim().is_empty()).collect();
            if non_empty.is_empty() {
                return lines.iter().map(|s| s.to_string()).collect();
            }
            if non_empty.iter().all(|s| s.trim_start().starts_with(p)) {
                lines
                    .iter()
                    .map(|s| {
                        let n = s.len() - s.trim_start().len();
                        match s[n..].strip_prefix(p) {
                            Some(rest) => format!("{}{}", &s[..n], rest.strip_prefix(' ').unwrap_or(rest)),
                            None => s.to_string(),
                        }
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
    }
    let (open, close) = block?;
    let (s, e) = if a == b { line_block(t, a, b, false) } else { (a, b) };
    let blk = &t[s..e];
    let tr = blk.trim();
    let out = if tr.starts_with(open) && tr.ends_with(close) && tr.len() >= open.len() + close.len() {
        let inner = &tr[open.len()..tr.len() - close.len()];
        let inner = inner.strip_prefix(' ').unwrap_or(inner);
        let inner = inner.strip_suffix(' ').unwrap_or(inner);
        blk.replacen(tr, inner, 1)
    } else {
        format!("{open} {blk} {close}")
    };
    let len = out.len();
    Some(Change::new(s, e, out, (s, s + len)))
}

// ---------- Mayúsculas / minúsculas ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Case {
    Upper,
    Lower,
    Title,
    Sentence,
    Invert,
}

pub fn convert_case(t: &str, a: usize, b: usize, case: Case) -> Option<Change> {
    map_selection(t, a, b, |s| {
        Some(match case {
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
            Case::Title | Case::Sentence => {
                let mut out = String::new();
                let mut start = true;
                for ch in s.chars() {
                    if start && ch.is_alphabetic() {
                        out.extend(ch.to_uppercase());
                        start = false;
                    } else {
                        out.extend(ch.to_lowercase());
                        start = match case {
                            Case::Title => !ch.is_alphanumeric(),
                            _ => start || matches!(ch, '.' | '!' | '?' | '\n'),
                        };
                    }
                }
                out
            }
            Case::Invert => s
                .chars()
                .flat_map(|c| if c.is_uppercase() { c.to_lowercase().collect::<Vec<_>>() } else { c.to_uppercase().collect() })
                .collect(),
        })
    })
}

// ---------- Herramientas ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tool {
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
}

pub fn tool(t: &str, a: usize, b: usize, tool: Tool) -> Option<Change> {
    let b64 = base64::engine::general_purpose::STANDARD;
    map_selection(t, a, b, |s| match tool {
        Tool::Base64Encode => Some(b64.encode(s.as_bytes())),
        Tool::Base64Decode => {
            let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            b64.decode(clean).ok().and_then(|v| String::from_utf8(v).ok())
        }
        Tool::UrlEncode => Some(
            s.bytes()
                .map(|c| if c.is_ascii_alphanumeric() || b"-._~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") })
                .collect(),
        ),
        Tool::UrlDecode => {
            let bytes = s.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%' && i + 2 < bytes.len() {
                    out.push(u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16).ok()?);
                    i += 3;
                } else {
                    out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
                    i += 1;
                }
            }
            String::from_utf8(out).ok()
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hash {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

pub fn hash(data: &str, kind: Hash) -> (&'static str, String) {
    use sha2::Digest;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    match kind {
        Hash::Md5 => ("MD5", hex(&md5::Md5::digest(data.as_bytes()))),
        Hash::Sha1 => ("SHA-1", hex(&sha1::Sha1::digest(data.as_bytes()))),
        Hash::Sha256 => ("SHA-256", hex(&sha2::Sha256::digest(data.as_bytes()))),
        Hash::Sha512 => ("SHA-512", hex(&sha2::Sha512::digest(data.as_bytes()))),
    }
}

/// Palabras del texto (y palabras clave extra) que empiezan por `partial`.
pub fn completions(text: &str, partial: &str) -> Vec<String> {
    if partial.is_empty() {
        return Vec::new();
    }
    let mut set = std::collections::BTreeSet::new();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if w.len() > partial.len() && w.starts_with(partial) {
            set.insert(w.to_string());
            if set.len() >= 200 {
                break;
            }
        }
    }
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(t: &str, c: &Change) -> String {
        format!("{}{}{}", &t[..c.start], c.text, &t[c.end..])
    }

    #[test]
    fn duplicate_and_move() {
        let t = "uno\ndos\ntres";
        assert_eq!(apply(t, &duplicate(t, 5, 5).unwrap()), "uno\ndos\ndos\ntres");
        assert_eq!(apply(t, &move_lines(t, 5, 5, true).unwrap()), "dos\nuno\ntres");
        assert_eq!(apply(t, &move_lines(t, 5, 5, false).unwrap()), "uno\ntres\ndos");
        assert_eq!(apply(t, &delete_lines(t, 5, 5).unwrap()), "uno\ntres");
    }

    #[test]
    fn sort_and_comment() {
        let t = "b\na\nb";
        assert_eq!(apply(t, &lines_op(t, 0, 0, LineOp::SortAsc).unwrap()), "a\nb\nb");
        assert_eq!(apply(t, &lines_op(t, 0, 0, LineOp::Unique).unwrap()), "b\na");
        let c = "  x = 1";
        let on = apply(c, &toggle_comment(c, 0, 0, "rs").unwrap());
        assert_eq!(on, "  // x = 1");
        assert_eq!(apply(&on, &toggle_comment(&on, 0, 0, "rs").unwrap()), c);
    }
}
