//! File bytes <-> editor text. The editor always holds `\n` line endings; the original
//! encoding and line ending are remembered so saving writes the file back the way it was.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Enc {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Latin1,
}

impl Enc {
    pub fn label(self) -> &'static str {
        match self {
            Enc::Utf8 => "UTF-8",
            Enc::Utf8Bom => "UTF-8 BOM",
            Enc::Utf16Le => "UTF-16 LE",
            Enc::Utf16Be => "UTF-16 BE",
            Enc::Latin1 => "Latin-1",
        }
    }
}

pub struct Decoded {
    pub text: String,
    pub enc: Enc,
    pub crlf: bool,
}

pub fn decode(bytes: &[u8]) -> Decoded {
    let (enc, raw) = if let Some(b) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (Enc::Utf8Bom, String::from_utf8_lossy(b).into_owned())
    } else if let Some(b) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (Enc::Utf16Le, utf16(b, u16::from_le_bytes))
    } else if let Some(b) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (Enc::Utf16Be, utf16(b, u16::from_be_bytes))
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => (Enc::Utf8, s.to_string()),
            // shortcut: treats all non-UTF-8 files as Latin-1 (not Windows-1252), upgrade with encoding_rs
            Err(_) => (Enc::Latin1, bytes.iter().map(|&b| b as char).collect()),
        }
    };
    let crlf = raw.contains("\r\n");
    Decoded { text: raw.replace("\r\n", "\n"), enc, crlf }
}

fn utf16(b: &[u8], f: fn([u8; 2]) -> u16) -> String {
    char::decode_utf16(b.chunks_exact(2).map(|c| f([c[0], c[1]])))
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

/// Returns the bytes plus the encoding actually used (Latin-1 falls back to UTF-8 rather than writing `?`).
pub fn encode(text: &str, enc: Enc, crlf: bool) -> (Vec<u8>, Enc) {
    let t = if crlf { text.replace('\n', "\r\n") } else { text.to_string() };
    match enc {
        Enc::Utf8 => (t.into_bytes(), enc),
        Enc::Utf8Bom => ([&[0xEF, 0xBB, 0xBF][..], t.as_bytes()].concat(), enc),
        Enc::Utf16Le => ([&[0xFF, 0xFE][..], &t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat(), enc),
        Enc::Utf16Be => ([&[0xFE, 0xFF][..], &t.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>()].concat(), enc),
        Enc::Latin1 => {
            if t.chars().all(|c| (c as u32) < 256) {
                (t.chars().map(|c| c as u8).collect(), enc)
            } else {
                (t.into_bytes(), Enc::Utf8)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(bytes: &[u8]) {
        let d = decode(bytes);
        let (out, enc) = encode(&d.text, d.enc, d.crlf);
        assert_eq!(enc, d.enc);
        assert_eq!(out, bytes, "{:?}", d.enc);
    }

    #[test]
    fn every_encoding_round_trips_byte_for_byte() {
        roundtrip(b"plain\nlf\n");
        roundtrip(b"crlf\r\nfile\r\n");
        roundtrip(&[0xEF, 0xBB, 0xBF, b'h', b'i', b'\r', b'\n']);
        roundtrip(&[0xFF, 0xFE, b'h', 0, 0xE9, 0, b'\n', 0]);
        roundtrip(&[0xFE, 0xFF, 0, b'h', 0, 0xE9]);
        roundtrip(&[b'c', b'a', b'f', 0xE9, b'\n']); // Latin-1 "café"
        roundtrip("héllo ✓".as_bytes());
    }

    #[test]
    fn decode_normalizes_to_lf() {
        let d = decode(b"a\r\nb");
        assert_eq!((d.text.as_str(), d.crlf), ("a\nb", true));
    }

    #[test]
    fn latin1_with_new_chars_falls_back_to_utf8() {
        let (bytes, enc) = encode("café ✓", Enc::Latin1, false);
        assert_eq!(enc, Enc::Utf8);
        assert_eq!(bytes, "café ✓".as_bytes());
    }
}
