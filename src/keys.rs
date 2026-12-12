//! Keyboard shortcuts the user can change. Settings store them as text such as `Ctrl+Shift+T`.

use std::{cell::RefCell, collections::BTreeMap};

use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};

thread_local! {
    /// The user's changes, mirrored from the settings so menus and tooltips can look them up anywhere.
    static OVERRIDES: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn set_overrides(keys: &BTreeMap<String, String>) {
    OVERRIDES.with_borrow_mut(|o| {
        if o != keys {
            o.clone_from(keys);
        }
    });
}

/// The user's choice for command `id` if there is one (empty text means "none"), else the default.
pub fn effective(id: &str, default: Option<KeyboardShortcut>) -> Option<KeyboardShortcut> {
    OVERRIDES.with_borrow(|o| match o.get(id) {
        Some(text) => parse(text),
        None => default,
    })
}

pub fn to_text(sc: KeyboardShortcut) -> String {
    let m = sc.modifiers;
    let mut out = String::new();
    for (on, name) in [(m.command || m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if on {
            out += name;
        }
    }
    out + sc.logical_key.name()
}

pub fn parse(text: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = text.split('+').collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut modifiers = Modifiers::NONE;
    for part in parts {
        modifiers |= match part {
            "Ctrl" => Modifiers::COMMAND,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            _ => return None,
        };
    }
    Some(KeyboardShortcut::new(modifiers, key))
}

/// A shortcut must not get in the way of typing or of the editor's own clipboard and undo keys.
pub fn allowed(sc: KeyboardShortcut) -> bool {
    let (m, k) = (sc.modifiers, sc.logical_key);
    if matches!(k, Key::ShiftLeft | Key::ShiftRight | Key::ControlLeft | Key::ControlRight | Key::AltLeft | Key::AltRight | Key::SuperLeft | Key::SuperRight) {
        return false;
    }
    let function_key = k.name().len() > 1 && k.name().starts_with('F') && k.name()[1..].chars().all(|c| c.is_ascii_digit());
    let editors_own = m.command && !m.alt && !m.shift && matches!(k, Key::A | Key::C | Key::V | Key::X | Key::Y | Key::Z);
    (m.command || m.alt || function_key) && !editors_own
}

pub enum Captured {
    Waiting,
    Cancel,
    Unbind,
    Bind(KeyboardShortcut),
    Refused,
}

/// Take the next key press for the "press a shortcut" button, so nothing else reacts to it.
pub fn capture(ctx: &Context) -> Captured {
    ctx.input_mut(|i| {
        let mut got = Captured::Waiting;
        i.events.retain(|e| {
            let Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
            if !matches!(got, Captured::Waiting) {
                return true;
            }
            let mut m = Modifiers::NONE;
            for (on, add) in [(modifiers.command || modifiers.ctrl, Modifiers::COMMAND), (modifiers.alt, Modifiers::ALT), (modifiers.shift, Modifiers::SHIFT)] {
                if on {
                    m |= add;
                }
            }
            got = match *key {
                Key::Escape if m.is_none() => Captured::Cancel,
                Key::Backspace | Key::Delete if m.is_none() => Captured::Unbind,
                k => {
                    let sc = KeyboardShortcut::new(m, k);
                    if allowed(sc) {
                        Captured::Bind(sc)
                    } else if m.is_none() {
                        Captured::Refused
                    } else {
                        return true; // a modifier on its own, or a clipboard key: keep waiting
                    }
                }
            };
            false
        });
        got
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_survives_being_saved_and_loaded() {
        for &k in Key::ALL {
            let sc = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
            assert_eq!(parse(&to_text(sc)), Some(sc), "{k:?}");
        }
        assert_eq!(parse(""), None);
        assert_eq!(parse("Hyper+T"), None);
    }

    #[test]
    fn typing_and_clipboard_keys_cannot_be_taken() {
        let ok = |t: &str| allowed(parse(t).unwrap());
        assert!(ok("Ctrl+T") && ok("Alt+Z") && ok("F7") && ok("Ctrl+Shift+C"));
        assert!(!ok("T") && !ok("Shift+T") && !ok("Ctrl+C") && !ok("Ctrl+Z") && !ok("F"));
    }

    #[test]
    fn overrides_replace_or_remove_defaults() {
        let d = parse("Ctrl+N");
        set_overrides(&[("New".to_string(), "Alt+N".to_string()), ("Save".to_string(), String::new())].into());
        assert_eq!(effective("New", d), parse("Alt+N"));
        assert_eq!(effective("Save", d), None);
        assert_eq!(effective("Open", d), d);
        set_overrides(&Default::default());
    }
}
