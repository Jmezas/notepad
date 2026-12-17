use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, UTF_8};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Eol {
    Lf,
    Crlf,
    Cr,
}

impl Eol {
    pub fn from_label(s: &str) -> Eol {
        match s {
            "CRLF" => Eol::Crlf,
            "CR" => Eol::Cr,
            _ => Eol::Lf,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Eol::Lf => "LF",
            Eol::Crlf => "CRLF",
            Eol::Cr => "CR",
        }
    }
    fn sep(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::Crlf => "\r\n",
            Eol::Cr => "\r",
        }
    }
}

pub struct Opened {
    pub text: String,
    pub encoding: &'static Encoding,
    pub eol: Eol,
}

fn detect_eol(s: &str) -> Eol {
    match s.find(['\r', '\n']) {
        Some(i) if s.as_bytes()[i] == b'\r' => {
            if s.as_bytes().get(i + 1) == Some(&b'\n') {
                Eol::Crlf
            } else {
                Eol::Cr
            }
        }
        _ => Eol::Lf,
    }
}

pub fn read(path: &Path) -> Result<Opened, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let encoding = match Encoding::for_bom(&bytes) {
        Some((e, _)) => e,
        None => {
            let mut det = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
            det.feed(&bytes, true);
            det.guess(None, chardetng::Utf8Detection::Allow)
        }
    };
    let (text, _, _) = encoding.decode(&bytes);
    let eol = detect_eol(&text);
    // El editor trabaja siempre con "\n".
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    Ok(Opened { text, encoding, eol })
}

pub fn write(path: &Path, text: &str, encoding: &'static Encoding, eol: Eol) -> Result<(), String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', eol.sep());
    let mut out: Vec<u8> = Vec::new();
    if encoding == UTF_16LE || encoding == UTF_16BE {
        let le = encoding == UTF_16LE;
        out.extend_from_slice(if le { &[0xFF, 0xFE] } else { &[0xFE, 0xFF] });
        for u in text.encode_utf16() {
            out.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
        }
    } else {
        let (bytes, _, bad) = encoding.encode(&text);
        if bad && encoding != UTF_8 {
            return Err(format!(
                "El texto tiene caracteres que {} no puede guardar. Cambia a UTF-8.",
                encoding.name()
            ));
        }
        out.extend_from_slice(&bytes);
    }
    fs::write(path, out).map_err(|e| e.to_string())
}
