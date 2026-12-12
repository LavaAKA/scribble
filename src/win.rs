//! The two things Windows does for us: the Recycle Bin and its built-in spell checker.

use std::{os::windows::ffi::OsStrExt, path::Path};

use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::S_OK,
        Globalization::{ISpellChecker, ISpellCheckerFactory, ISpellingError, SpellCheckerFactory},
        System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
        UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW},
    },
};

/// Move a file or folder to the Recycle Bin. Windows warns first if it could only delete it for good.
pub fn recycle(path: &Path) -> bool {
    // the API wants a list of names, ended by two NULs
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    // SAFETY: `from` outlives the call and is double-NUL terminated.
    let code = unsafe { SHFileOperationW(&mut op) };
    code == 0 && !op.fAnyOperationsAborted.as_bool()
}

pub struct Speller(ISpellChecker);

impl Speller {
    /// None if Windows has no English dictionary.
    pub fn new() -> Option<Self> {
        // SAFETY: plain COM calls with valid arguments.
        unsafe {
            // usually already running on the UI thread; asking again is harmless
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: ISpellCheckerFactory = CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            factory.CreateSpellChecker(&HSTRING::from("en-US")).ok().map(Speller)
        }
    }

    /// Misspelled spans as char ranges.
    pub fn check(&self, text: &str) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        // SAFETY: COM enumeration; each error object is checked before use.
        unsafe {
            let Ok(errors) = self.0.Check(&HSTRING::from(text)) else { return vec![] };
            loop {
                let mut e: Option<ISpellingError> = None;
                if errors.Next(&mut e) != S_OK {
                    break;
                }
                let Some(e) = e else { break };
                if let (Ok(start), Ok(len)) = (e.StartIndex(), e.Length()) {
                    found.push((start as usize, (start + len) as usize));
                }
            }
        }
        utf16_to_chars(text, &found)
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        // SAFETY: each returned string is copied, then freed with the COM allocator.
        unsafe {
            let Ok(list) = self.0.Suggest(&HSTRING::from(word)) else { return out };
            while out.len() < 6 {
                let mut item = [PWSTR::null()];
                if list.Next(&mut item, None) != S_OK {
                    break;
                }
                if let Ok(s) = item[0].to_string() {
                    out.push(s);
                }
                CoTaskMemFree(Some(item[0].0 as *const _));
            }
        }
        out
    }

    /// Add to the user's Windows dictionary.
    pub fn add(&self, word: &str) {
        // SAFETY: plain COM call.
        let _ = unsafe { self.0.Add(&HSTRING::from(word)) };
    }
}

/// Windows counts UTF-16 units; the editor counts chars.
fn utf16_to_chars(text: &str, ranges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut map = Vec::with_capacity(text.len() + 1);
    for (i, c) in text.chars().enumerate() {
        map.extend(std::iter::repeat_n(i, c.len_utf16()));
    }
    map.push(text.chars().count());
    ranges.iter().filter_map(|&(a, b)| Some((*map.get(a)?, *map.get(b)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_become_char_offsets() {
        assert_eq!(utf16_to_chars("😀 teh é", &[(3, 6), (7, 8)]), [(2, 5), (6, 7)]);
    }

    #[test]
    fn windows_spell_checker_finds_a_typo() {
        let Some(sp) = Speller::new() else { return };
        assert_eq!(sp.check("The lighthouse has a freind."), [(21, 27)]);
        assert!(sp.suggest("freind").iter().any(|s| s == "friend"));
    }
}
